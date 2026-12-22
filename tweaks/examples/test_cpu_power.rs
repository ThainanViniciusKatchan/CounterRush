use std::env;
use tweaks::cpu_power::{
    apply_cpu_epp_session, apply_cpu_epp_session_with_path, get_cpu_power_status,
    rollback_cpu_epp_session, rollback_cpu_epp_session_with_path, CpuPowerStatus,
    TARGET_PERFEPP1_AC, TARGET_PERFEPP_AC,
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
        Some(100) => "100% (Bloqueio legado detectado)".to_string(),
        Some(v) => format!("{}%", v),
        None => "Não configurado / Não detectado".to_string(),
    }
}

fn print_status(status: &CpuPowerStatus) {
    println!("\n================================================================================");
    println!("         STATUS DE ENERGIA DA CPU (EPP EM JOGO) - COUNTER RUSH");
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
            "[PADRAO] EPP não está em 0%"
        }
    );

    println!("\n3. Ociosidade (IDLEPROMOTE / IDLEDEMOTE - apenas leitura diagnóstica):");
    println!("   - IDLEPROMOTE AC: {}", format_idle_threshold(status.idle_promote_ac));
    println!("   - IDLEDEMOTE  AC: {}", format_idle_threshold(status.idle_demote_ac));

    println!("\n--------------------------------------------------------------------------------");
    println!("Status: {}", if status.is_epp_optimized() { "Applied" } else { "Default" });
    println!("--------------------------------------------------------------------------------\n");
}

fn print_usage() {
    println!("Uso: cargo run -p tweaks --example test_cpu_power -- [OPÇÃO]\n");
    println!("Opções:");
    println!("  --status        Exibe o estado atual (AC/DC) de PERFEPP e PERFEPP1");
    println!("  --apply         Aplica EPP = 0% apenas em AC (com snapshot atômico)");
    println!("  --rollback      Restaura os valores originais AC a partir do snapshot");
    println!("  --verify-cycle  Testa ciclo completo em snapshot temporário (apply -> valida -> rollback)");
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
        "counterrush_verify_cpu_epp_rollback_{}.json",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&temp_snap);

    println!("1. Lendo estado inicial do plano de energia...");
    let before = match get_cpu_power_status() {
        Ok(st) => st,
        Err(e) => handle_error("ler status inicial", e),
    };
    print_status(&before);

    println!("2. Aplicando EPP = 0% (AC-only) usando snapshot temporário...");
    if let Err(e) = apply_cpu_epp_session_with_path(&temp_snap, None) {
        let _ = std::fs::remove_file(&temp_snap);
        handle_error("aplicar EPP da CPU", e);
    }

    let after_apply = match get_cpu_power_status() {
        Ok(st) => st,
        Err(e) => {
            let _ = rollback_cpu_epp_session_with_path(&temp_snap);
            let _ = std::fs::remove_file(&temp_snap);
            handle_error("ler status pós-aplicação", e);
        }
    };

    let ac_ok = after_apply.perf_epp_ac == Some(TARGET_PERFEPP_AC)
        && (!before.is_perf_epp1_supported()
            || after_apply.perf_epp1_ac == Some(TARGET_PERFEPP1_AC));

    let dc_preserved = after_apply.perf_epp_dc == before.perf_epp_dc
        && after_apply.perf_epp1_dc == before.perf_epp1_dc
        && after_apply.idle_promote_ac == before.idle_promote_ac
        && after_apply.idle_demote_ac == before.idle_demote_ac;

    println!("   - EPP AC após apply otimizado? {}", if ac_ok { "SIM" } else { "NÃO" });
    println!("   - DC e idle preservados intactos? {}", if dc_preserved { "SIM" } else { "NÃO" });

    println!("3. Executando rollback completo a partir do snapshot temporário...");
    if let Err(e) = rollback_cpu_epp_session_with_path(&temp_snap) {
        let _ = std::fs::remove_file(&temp_snap);
        handle_error("executar rollback de EPP", e);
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

    println!("\n[SUCESSO] Ciclo completo validado (apply EPP-only AC, idle/DC intactos, rollback exato)!");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let action = args.get(1).map(|s| s.as_str()).unwrap_or("--status");

    match action {
        "--apply" => {
            println!("Aplicando otimização EPP = 0% em AC...");
            match apply_cpu_epp_session(None) {
                Ok(()) => {
                    println!("[SUCESSO] EPP = 0% aplicado e ativado!");
                    if let Ok(st) = get_cpu_power_status() {
                        print_status(&st);
                    }
                }
                Err(e) => handle_error("aplicar EPP", e),
            }
        }
        "--rollback" => {
            println!("Restaurando configurações de EPP a partir do snapshot...");
            match rollback_cpu_epp_session() {
                Ok(true) => {
                    println!("[SUCESSO] Configurações de EPP restauradas!");
                    if let Ok(st) = get_cpu_power_status() {
                        print_status(&st);
                    }
                }
                Ok(false) => {
                    println!("[INFO] Nenhum snapshot pendente encontrado em disco.");
                }
                Err(e) => handle_error("restaurar EPP", e),
            }
        }
        "--status" => match get_cpu_power_status() {
            Ok(status) => print_status(&status),
            Err(e) => handle_error("consultar status de EPP", e),
        },
        "--verify-cycle" => run_verify_cycle(),
        "--help" | "-h" => print_usage(),
        other => {
            eprintln!("Opção desconhecida: {}", other);
            print_usage();
        }
    }
}
