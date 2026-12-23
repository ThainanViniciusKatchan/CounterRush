use std::io::{self, BufRead};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use core::clips::{
    install_gsi_cfg, resolve_clips_config_path, ClipCaptureService, ClipsConfig, GsiHttpServer,
    GsiPayload, GsiTracker, MultiKillAggregator,
};

fn print_usage() {
    println!("Uso: cargo run -p core --example clips_daemon -- [opções]");
    println!("  --config <caminho>     Caminho do config/clips.json");
    println!("  --install-cfg [pasta]  Gera gamestate_integration_counterrush.cfg na pasta cfg do CS2");
    println!("  --gsi-only             Inicia apenas o listener HTTP GSI (não requer FFmpeg)");
    println!("  --help                 Exibe esta ajuda");
}

fn wait_for_enter() {
    println!("Pressione ENTER para encerrar com segurança...");
    let stdin = io::stdin();
    let mut line = String::new();
    let _ = stdin.lock().read_line(&mut line);
}

fn run_gsi_only(config: &ClipsConfig) -> Result<(), Box<dyn std::error::Error>> {
    config.validate()?;
    let (tx, rx) = mpsc::channel::<GsiPayload>();
    let server = GsiHttpServer::start(
        &config.gsi_host,
        config.gsi_port,
        config.normalized_endpoint_path(),
        config.gsi_auth_token.clone(),
        tx,
    )?;
    println!(
        "[Clips] Modo --gsi-only ativo em http://{}{}",
        server.bound_addr(),
        config.normalized_endpoint_path()
    );

    let stop_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_worker = std::sync::Arc::clone(&stop_flag);
    let trigger_on_kill = config.trigger_on_kill;
    let trigger_on_headshot = config.trigger_on_headshot;
    let post_kill_delay = Duration::from_secs(config.post_kill_delay_secs);
    let multi_kill_window = Duration::from_secs(config.multi_kill_window_secs);

    let worker = std::thread::spawn(move || {
        let mut tracker = GsiTracker::new(trigger_on_kill, trigger_on_headshot);
        let mut aggregator = MultiKillAggregator::new(post_kill_delay, multi_kill_window);
        while !stop_worker.load(std::sync::atomic::Ordering::SeqCst) {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(payload) => {
                    if let Some(kill) = tracker.process(&payload) {
                        println!(
                            "[GSI] Kill detectada: +{} kill(s), +{} hs (round: {:?}, mapa: {:?})",
                            kill.delta_kills, kill.delta_headshots, kill.round_number, kill.map_name
                        );
                        if let Some(trigger) = aggregator.on_kill(kill, Instant::now()) {
                            println!(
                                "[GSI] Gatilho de clip: {} (kills={}, hs={}, mapa={:?})",
                                trigger.reason_label,
                                trigger.kills,
                                trigger.headshots,
                                trigger.map_name
                            );
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if let Some(trigger) = aggregator.poll_ready(Instant::now()) {
                println!(
                    "[GSI] Gatilho de clip: {} (kills={}, hs={}, mapa={:?})",
                    trigger.reason_label, trigger.kills, trigger.headshots, trigger.map_name
                );
            }
        }
    });

    wait_for_enter();
    stop_flag.store(true, std::sync::atomic::Ordering::SeqCst);
    server.stop();
    let _ = worker.join();
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut config_path = resolve_clips_config_path();
    let mut install_cfg = false;
    let mut install_dir: Option<PathBuf> = None;
    let mut gsi_only = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                print_usage();
                return Ok(());
            }
            "--config" => {
                let next = args
                    .get(i + 1)
                    .ok_or("Informe o caminho após --config")?;
                config_path = PathBuf::from(next);
                i += 2;
            }
            "--install-cfg" => {
                install_cfg = true;
                if let Some(next) = args.get(i + 1).filter(|s| !s.starts_with("--")) {
                    install_dir = Some(PathBuf::from(next));
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "--gsi-only" => {
                gsi_only = true;
                i += 1;
            }
            other => {
                return Err(format!("Argumento desconhecido: {other}").into());
            }
        }
    }

    let config = ClipsConfig::load_or_create(&config_path)?;
    println!("[Clips] Configuração carregada de {}", config_path.display());

    if install_cfg {
        let target = install_gsi_cfg(&config, install_dir.as_deref())?;
        println!("[Clips] Arquivo GSI gravado em {}", target.display());
        return Ok(());
    }

    if gsi_only {
        return run_gsi_only(&config);
    }

    let service = ClipCaptureService::new(config)?;
    service.start()?;
    println!(
        "[Clips] Serviço ativo (GSI em {}{}, buffer em {}, saída em {}).",
        service
            .bound_gsi_addr()
            .map(|a| format!("http://{a}"))
            .unwrap_or_default(),
        service.config().normalized_endpoint_path(),
        service.config().temp_buffer_dir.display(),
        service.config().output_clips_dir.display()
    );

    wait_for_enter();
    service.stop();
    println!("[Clips] Encerrado com segurança.");
    Ok(())
}
