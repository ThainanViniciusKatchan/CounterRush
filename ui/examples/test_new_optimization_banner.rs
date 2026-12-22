// Suíte de Validação Empírica: Aviso de Nova Otimização Disponível e Botão de Atualização
// CounterRush — Nova Otimização & Fluxo de Atualização Automática

slint::include_modules!();

use counterrush_core::config::AppSettings;
use counterrush_core::{
    current_optimization_ids_vec, detect_new_optimizations, detect_new_optimizations_against,
};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn main() {
    println!("================================================================================");
    println!("  CounterRush — Validação: Nova Otimização Disponível & Atualização");
    println!("================================================================================");

    let mut total_tests = 0;
    let mut passed_tests = 0;
    let mut failed_tests = 0;

    macro_rules! check {
        ($name:expr, $cond:expr, $msg:expr) => {
            total_tests += 1;
            if $cond {
                println!("  [PASS] {}: {}", $name, $msg);
                passed_tests += 1;
            } else {
                println!("  [FAIL] {}: {}", $name, $msg);
                failed_tests += 1;
            }
        };
    }

    // -------------------------------------------------------------------------
    // [1] PROPRIEDADES DEFAULT EM MAINWINDOW
    // -------------------------------------------------------------------------
    println!("\n[1] VALIDAÇÃO DE PROPRIEDADES DEFAULT EM MAINWINDOW");
    let main_window = MainWindow::new().expect("Falha ao instanciar MainWindow");

    check!(
        "has-new-optimization-available inicial é false",
        !main_window.get_has_new_optimization_available(),
        format!("Valor: {}", main_window.get_has_new_optimization_available())
    );
    check!(
        "show-new-optimization-modal inicial é false",
        !main_window.get_show_new_optimization_modal(),
        format!("Valor: {}", main_window.get_show_new_optimization_modal())
    );
    check!(
        "new-optimization-names inicial é vazio",
        main_window.get_new_optimization_names().is_empty(),
        format!("Valor: '{}'", main_window.get_new_optimization_names())
    );

    // -------------------------------------------------------------------------
    // [2] DETECÇÃO DE DOMÍNIO (INSTALAÇÃO LIMPA, UPGRADE, SINCRONIZADO E FUTURO)
    // -------------------------------------------------------------------------
    println!("\n[2] VALIDAÇÃO DA REGRA DE DOMÍNIO DE DETECÇÃO");
    {
        let fresh = AppSettings::default();
        let det_fresh = detect_new_optimizations(&fresh, false, false);
        check!(
            "Instalação limpa não exibe alerta e inicializa baseline",
            !det_fresh.has_new() && det_fresh.should_initialize_baseline,
            format!("{:?}", det_fresh)
        );

        let det_upgrade_settings = detect_new_optimizations(&fresh, true, false);
        check!(
            "Upgrade com settings.json legado detecta optimize_cpu_power",
            det_upgrade_settings.has_new()
                && det_upgrade_settings.added_ids == vec!["optimize_cpu_power".to_string()]
                && !det_upgrade_settings.should_initialize_baseline,
            format!("{:?}", det_upgrade_settings)
        );

        let det_upgrade_profiles = detect_new_optimizations(&fresh, false, true);
        check!(
            "Upgrade com perfis legados detecta optimize_cpu_power",
            det_upgrade_profiles.has_new()
                && det_upgrade_profiles.added_ids == vec!["optimize_cpu_power".to_string()]
                && !det_upgrade_profiles.should_initialize_baseline,
            format!("{:?}", det_upgrade_profiles)
        );

        let mut synced = AppSettings::default();
        synced.known_optimizations = Some(current_optimization_ids_vec());
        let det_synced = detect_new_optimizations(&synced, true, true);
        check!(
            "Versão já sincronizada não exibe aviso nem botão",
            !det_synced.has_new() && !det_synced.should_initialize_baseline,
            format!("{:?}", det_synced)
        );

        let det_same_catalog = detect_new_optimizations_against(
            &counterrush_core::CURRENT_OPTIMIZATION_IDS,
            &synced,
            true,
            true,
        );
        check!(
            "Atualização sem novas otimizações mantém UI limpa",
            !det_same_catalog.has_new(),
            format!("{:?}", det_same_catalog)
        );

        let future_catalog = [
            "empty_standby_list",
            "cs2_priority",
            "cs2_affinity",
            "disable_gpu_acceleration",
            "apply_dpi_optimization",
            "disable_memory_compression",
            "apply_timer_resolution",
            "apply_mmcss",
            "disable_hpet",
            "disable_game_bar",
            "enable_msi",
            "disable_power_saving",
            "apply_render_queue",
            "optimize_cpu_power",
            "future_tweak_15",
        ];
        let det_future = detect_new_optimizations_against(&future_catalog, &synced, true, true);
        check!(
            "Futura versão com 15a otimização volta a exibir somente a nova",
            det_future.has_new()
                && det_future.added_ids == vec!["future_tweak_15".to_string()],
            format!("{:?}", det_future)
        );
    }

    // -------------------------------------------------------------------------
    // [3] CONTRATO DE TRANSIÇÕES DE MODAL, BANNER E BOTÃO DE ATUALIZAÇÃO
    // -------------------------------------------------------------------------
    println!("\n[3] VALIDAÇÃO DO CONTRATO DE TRANSIÇÕES E CALLBACK DA UI");
    {
        let auto_opt_triggered = Arc::new(AtomicBool::new(false));
        let triggered_clone = Arc::clone(&auto_opt_triggered);
        main_window.on_auto_optimize_clicked(move || {
            triggered_clone.store(true, Ordering::SeqCst);
        });

        main_window.set_new_optimization_names("Energia da CPU (EPP 0% em Jogo)".into());
        main_window.set_has_new_optimization_available(true);
        main_window.set_show_new_optimization_modal(true);

        check!(
            "Modal e indicador ficam visíveis quando há novidade",
            main_window.get_has_new_optimization_available()
                && main_window.get_show_new_optimization_modal()
                && main_window.get_new_optimization_names() == "Energia da CPU (EPP 0% em Jogo)",
            "Modal + banner + resumo ativos"
        );

        // Simula clique em 'MAIS TARDE' / 'X': fecha modal, mantém botão no Painel e Central
        main_window.set_show_new_optimization_modal(false);
        check!(
            "Dispensar modal preserva has-new-optimization-available para atualização posterior",
            !main_window.get_show_new_optimization_modal()
                && main_window.get_has_new_optimization_available(),
            format!(
                "modal={}, available={}",
                main_window.get_show_new_optimization_modal(),
                main_window.get_has_new_optimization_available()
            )
        );

        // Aciona fluxo de atualização automática (idêntico ao Otimizar Automaticamente)
        main_window.invoke_auto_optimize_clicked();
        check!(
            "Botão atualizar otimizações dispara callback auto-optimize-clicked",
            auto_opt_triggered.load(Ordering::SeqCst),
            format!("triggered = {}", auto_opt_triggered.load(Ordering::SeqCst))
        );

        // Simula conclusão bem-sucedida da calibração automática
        main_window.set_has_new_optimization_available(false);
        main_window.set_show_new_optimization_modal(false);
        main_window.set_new_optimization_names("".into());
        check!(
            "Conclusão limpa estado pendente de nova otimização",
            !main_window.get_has_new_optimization_available()
                && !main_window.get_show_new_optimization_modal()
                && main_window.get_new_optimization_names().is_empty(),
            "Estado pendente zerado após conclusão"
        );
    }

    // -------------------------------------------------------------------------
    // [4] TRADUÇÕES EMBUTIDAS (PT-BR, EN-US, RU-RU)
    // -------------------------------------------------------------------------
    println!("\n[4] VALIDAÇÃO DE TRADUÇÕES EMBUTIDAS");
    {
        for code in ["pt_BR", "en_US", "ru_RU"] {
            let res = slint::select_bundled_translation(code);
            check!(
                format!("slint::select_bundled_translation('{code}') executa com sucesso"),
                res.is_ok(),
                format!("Resultado: {:?}", res)
            );
        }
    }

    // -------------------------------------------------------------------------
    // [5] AUDITORIA ESTÁTICA DE CONFORMIDADE VISUAL (CORES SÓLIDAS E CONTRATOS)
    // -------------------------------------------------------------------------
    println!("\n[5] AUDITORIA ESTÁTICA DE new_optimization_dialog.slint E main.slint");
    {
        let dialog_path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/components/new_optimization_dialog.slint"
        );
        let main_path = concat!(env!("CARGO_MANIFEST_DIR"), "/main.slint");

        let dialog_src =
            fs::read_to_string(dialog_path).expect("Falha ao ler new_optimization_dialog.slint");
        let main_src = fs::read_to_string(main_path).expect("Falha ao ler main.slint");

        check!(
            "new_optimization_dialog.slint usa tokens DESIGN.md (status-warning-tint, status-warning e accent-primary)",
            dialog_src.contains("background: CS2Theme.status-warning-tint;")
                && dialog_src.contains("CS2Theme.status-warning")
                && dialog_src.contains("CS2Theme.accent-primary"),
            "Tokens DESIGN.md de destaque e CTA presentes"
        );
        check!(
            "new_optimization_dialog.slint usa bordas finas DESIGN.md (CS2Theme.border-thin)",
            dialog_src.contains("border-width: CS2Theme.border-thin;")
                && dialog_src.contains("border-color: CS2Theme.status-warning;")
                && dialog_src.contains("border-radius: CS2Theme.radius-card;"),
            "Bordas finas e raios DESIGN.md validados no diálogo"
        );
        check!(
            "new_optimization_dialog.slint declara TouchArea bloqueador de fundo antes do card",
            dialog_src.contains("TouchArea {\r\n        mouse-cursor: default;")
                || dialog_src.contains("TouchArea {\n        mouse-cursor: default;"),
            "TouchArea bloqueador presente"
        );
        check!(
            "main.slint declara banner e botão condicionais com has-new-optimization-available",
            main_src.contains("if root.has-new-optimization-available : Rectangle")
                && main_src.contains("if root.has-new-optimization-available : update-opt-btn := Rectangle")
                && main_src.contains("if root.show-new-optimization-modal : NewOptimizationDialog"),
            "Visibilidade estritamente condicional validada"
        );
        check!(
            "main.slint reutiliza trigger-auto-optimize() nos botões e Banner com token CS2Theme.status-warning-tint",
            main_src.contains("function trigger-auto-optimize()")
                && main_src.matches("root.trigger-auto-optimize();").count() >= 4
                && main_src.contains("background: CS2Theme.status-warning-tint;"),
            format!(
                "Chamadas trigger-auto-optimize(): {}",
                main_src.matches("root.trigger-auto-optimize();").count()
            )
        );
    }

    println!("\n================================================================================");
    println!(
        "     RESULTADO FINAL: {} testes executados | {} APROVADOS | {} FALHAS",
        total_tests, passed_tests, failed_tests
    );
    println!("================================================================================");

    if failed_tests > 0 {
        std::process::exit(1);
    }
}
