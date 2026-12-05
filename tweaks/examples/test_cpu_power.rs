use std::env;
use tweaks::cpu_power::{
    apply_cpu_power_optimization, apply_cpu_power_with_snapshot_path, get_cpu_power_status,
    rollback_cpu_power_optimization, rollback_cpu_power_with_snapshot_path, CpuPowerStatus,
    TARGET_IDLEDEMOTE_AC, TARGET_IDLEPROMOTE_AC, TARGET_PERFEPP1_AC, TARGET_PERFEPP_AC,
};
use tweaks::TweakError;
use windows_api::WindowsApiError;

fn format_epp(val: Option<u32>, supported: bool) -> String {
    if !supported {
        return "Não exposto pelo hardware/SO (ignorado de forma tolerante)".to_string();
    }
    match val {
        Some(0) => "0% (Desempenho Máximo - Subida imediata de clock)".to_string(),
        Some(v) => format!("{}%", v),
        None => "Não configurado / Não detectado".to_string(),
    }
}

fn format_idle_threshold(val: Option<u32>) -> String {
    match val {
        Some(100) => "100% (Sono Profundo desativado - Sono leve mantido)".to_string(),
        Some(v) => format!("{}%", v),
        None => "Não configurado / Não detectado".to_string(),
    }
}

fn print_status(status: &CpuPowerStatus) {
    println!("\n================================================================================");
    println!("         STATUS DE ENERGIA DA CPU (EPP & C-STATES) - COUNTER RUSH");
    println!("================================================================================\n");

    println!("Esquema de Energia Ativo: {}", status.active_scheme_guid);

    println!("\n1. EPP da CPU (PERFEPP - 36687f9e-e3a5-4dbf-b1dc-15eb381c6863):");
    println!("   - Na Tomada (AC):  {}", format_epp(status.perf_epp_ac, true));
    println!("   - Na Bateria (DC): {} (preservado)", format_epp(status.perf_epp_dc, true));

    println!("\n2. EPP Classe de Eficiência 1 (PERFEPP1 - 36687f9e-e3a5-4dbf-b1dc-15eb381c6864):");
    println!(
        "   - Suportado no sistema: {}",
        if status.is_perf_epp1_supported() { "Sim" } else { "Não" }
    );
    println!(
        "   - Na Tomada (AC):  {}",
        format_epp(status.perf_epp1_ac, status.is_perf_epp1_supported())
    );
    println!(
        "   - Na Bateria (DC): {} (preservado)",
        format_epp(status.perf_epp1_dc, status.perf_epp1_dc.is_some())
    );
    println!(
        "   - Status EPP: {}",
        if status.is_epp_optimized() {
            "[OK] OTIMIZADO (EPP = 0%)"
        } else {
            "[AVISO] EPP não está em 0%"
        }
    );

    println!("\n3. Promoção de Ociosidade (IDLEPROMOTE - 7b224883-b3cc-4d79-819f-8374152cbe7c):");
    println!("   - Na Tomada (AC):  {}", format_idle_threshold(status.idle_promote_ac));
    println!("   - Na Bateria (DC): {} (preservado)", format_idle_threshold(status.idle_promote_dc));

    println!("\n4. Rebaixamento de Ociosidade (IDLEDEMOTE - 4b92d758-5a24-4851-a470-815d78aee119):");
    println!("   - Na Tomada (AC):  {}", format_idle_threshold(status.idle_demote_ac));
    println!("   - Na Bateria (DC): {} (preservado)", format_idle_threshold(status.idle_demote_dc));
    println!(
        "   - Status C-States: {}",
        if status.is_idle_optimized() {
            "[OK] OTIMIZADO (Sono Profundo desativado em AC)"
        } else {
            "[AVISO] Sono Profundo permitido em AC"
        }
    );

    println!("\n--------------------------------------------------------------------------------");
    println!(
        "Conformidade Geral da CPU: {}",
        if status.is_all_optimized() {
            "OTIMIZADA (EPP = 0% e Sono Profundo = 100% em AC; DC preservado)"
        } else {
            "CONFIGURAÇÃO PADRÃO / PARCIAL DO WINDOWS."
        }
    );
    println!("Status: {}", if status.is_all_optimized() { "Applied" } else { "Default" });
    println!("--------------------------------------------------------------------------------\n");
}

fn print_usage() {
    println!("Uso: cargo run -p tweaks --example test_cpu_power -- [OPÇÃO]\n");
    println!("Opções:");
    println!("  --status        Exibe o estado atual (AC/DC) de PERFEPP, PERFEPP1, IDLEPROMOTE e IDLEDEMOTE");
    println!("  --apply         Aplica EPP = 0% e Sono Profundo = 100% apenas em AC (com snapshot)");
    println!("  --rollback      Restaura os valores originais AC a partir do snapshot (ou padrão)");
    println!("  --verify-cycle  Testa ciclo completo em snapshot temporário (leitura -> apply -> valida AC/DC -> rollback)");
}

fn handle_error(action: &str, err: TweakError) -> ! {
    match err {
        TweakError::WindowsApi(WindowsApiError::AccessDenied) => {
            eprintln!("[ERRO] Acesso negado ao {action}. Execute o terminal PowerShell como Administrador.");
        }
        other => {
            eprintln!("[ERRO] Falha ao {action}: {other}");
        }
    }
    std::process::exit(1);
}

fn run_verify_cycle() {
    let temp_snap = env::temp_dir().join(format!(
        "counterrush_verify_cpu_power_snapshot_{}.json",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&temp_snap);

    println!("1. Lendo estado inicial do plano de energia...");
    let before = match get_cpu_power_status() {
        Ok(st) => st,
        Err(e) => handle_error("ler status inicial", e),
    };
    print_status(&before);

    println!("2. Aplicando otimização de CPU (AC-only) usando snapshot temporário...");
    if let Err(e) = apply_cpu_power_with_snapshot_path(&temp_snap) {
        let _ = std::fs::remove_file(&temp_snap);
        handle_error("aplicar otimização de CPU", e);
    }

    let after_apply = match get_cpu_power_status() {
        Ok(st) => st,
        Err(e) => {
            let _ = rollback_cpu_power_with_snapshot_path(&temp_snap);
            let _ = std::fs::remove_file(&temp_snap);
            handle_error("ler status pós-aplicação", e);
        }
    };

    let ac_ok = after_apply.perf_epp_ac == Some(TARGET_PERFEPP_AC)
        && (!before.is_perf_epp1_supported()
            || after_apply.perf_epp1_ac == Some(TARGET_PERFEPP1_AC))
        && after_apply.idle_promote_ac == Some(TARGET_IDLEPROMOTE_AC)
        && after_apply.idle_demote_ac == Some(TARGET_IDLEDEMOTE_AC);

    let dc_preserved = after_apply.perf_epp_dc == before.perf_epp_dc
        && after_apply.perf_epp1_dc == before.perf_epp1_dc
        && after_apply.idle_promote_dc == before.idle_promote_dc
        && after_apply.idle_demote_dc == before.idle_demote_dc;

    println!("   - AC após apply otimizado? {}", if ac_ok { "SIM" } else { "NÃO" });
    println!("   - DC preservado intacto?   {}", if dc_preserved { "SIM" } else { "NÃO" });

    println!("3. Executando rollback completo a partir do snapshot temporário...");
    if let Err(e) = rollback_cpu_power_with_snapshot_path(&temp_snap) {
        let _ = std::fs::remove_file(&temp_snap);
        handle_error("executar rollback de CPU", e);
    }

    let after_rollback = match get_cpu_power_status() {
        Ok(st) => st,
        Err(e) => {
            let _ = std::fs::remove_file(&temp_snap);
            handle_error("ler status pós-rollback", e);
        }
    };

    let restored_ok = after_rollback == before;
    let snap_cleaned = !temp_snap.exists();
    let _ = std::fs::remove_file(&temp_snap);

    println!("   - Estado AC e DC idênticos ao inicial? {}", if restored_ok { "SIM" } else { "NÃO" });
    println!("   - Snapshot temporário removido?        {}", if snap_cleaned { "SIM" } else { "NÃO" });

    if !ac_ok || !dc_preserved || !restored_ok || !snap_cleaned {
        eprintln!("\n[FALHA] Verificação do ciclo completo detectou divergência.");
        print_status(&after_rollback);
        std::process::exit(1);
    }

    println!("\n[SUCESSO] Ciclo completo validado (apply AC-only, DC preservado, rollback exato)!");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let action = args.get(1).map(|s| s.as_str()).unwrap_or("--status");

    match action {
        "--apply" => {
            println!("Aplicando otimização de energia da CPU (EPP = 0%, Sono Profundo = 100% em AC)...");
            match apply_cpu_power_optimization() {
                Ok(()) => {
                    println!("[SUCESSO] Otimização de energia da CPU aplicada e ativada!");
                    if let Ok(st) = get_cpu_power_status() {
                        print_status(&st);
                    }
                }
                Err(e) => handle_error("aplicar otimização de energia da CPU", e),
            }
        }
        "--rollback" => {
            println!("Restaurando configurações de energia da CPU a partir do snapshot...");
            match rollback_cpu_power_optimization() {
                Ok(()) => {
                    println!("[SUCESSO] Configurações de energia da CPU restauradas!");
                    if let Ok(st) = get_cpu_power_status() {
                        print_status(&st);
                    }
                }
                Err(e) => handle_error("restaurar energia da CPU", e),
            }
        }
        "--status" => match get_cpu_power_status() {
            Ok(status) => print_status(&status),
            Err(e) => handle_error("consultar status de energia da CPU", e),
        },
        "--verify-cycle" => run_verify_cycle(),
        "--help" | "-h" => print_usage(),
        other => {
            eprintln!("Opção desconhecida: {}", other);
            print_usage();
        }
    }
}
