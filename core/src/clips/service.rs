use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use config::ClipsConfig;

use crate::clips::gsi::{
    install_gsi_cfg, ClipTriggerEvent, GsiHttpServer, GsiPayload, GsiTracker, MultiKillAggregator,
};
use crate::clips::recorder::FfmpegRecorder;
use crate::clips::remuxer::{format_remux_log, ClipRemuxer, RemuxReport};
use crate::clips::ring_buffer::{RingBuffer, StagedSegments};
use crate::clips::ClipError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipsRuntimeStatus {
    Stopped,
    Running,
    Error(String),
}

pub trait RecorderBackend: Send + Sync {
    fn start(&self, config: &ClipsConfig) -> Result<(), ClipError>;
    fn stop(&self);
    fn is_running(&self) -> bool;
}

impl RecorderBackend for FfmpegRecorder {
    fn start(&self, config: &ClipsConfig) -> Result<(), ClipError> {
        FfmpegRecorder::start(self, config)
    }

    fn stop(&self) {
        FfmpegRecorder::stop(self);
    }

    fn is_running(&self) -> bool {
        FfmpegRecorder::is_running(self)
    }
}

pub trait RemuxBackend: Send + Sync {
    fn remux(
        &self,
        staged: &StagedSegments,
        trigger: &ClipTriggerEvent,
    ) -> Result<RemuxReport, ClipError>;
}

impl RemuxBackend for ClipRemuxer {
    fn remux(
        &self,
        staged: &StagedSegments,
        trigger: &ClipTriggerEvent,
    ) -> Result<RemuxReport, ClipError> {
        ClipRemuxer::remux(self, staged, trigger)
    }
}

pub type ClipEventCallback = Arc<dyn Fn(RemuxReport) + Send + Sync + 'static>;

pub struct ClipCaptureService {
    config: ClipsConfig,
    live_config: Arc<RwLock<ClipsConfig>>,
    config_revision: Arc<AtomicU64>,
    recorder: Arc<dyn RecorderBackend>,
    remuxer: Arc<dyn RemuxBackend>,
    ring_buffer: RingBuffer,
    running: Arc<AtomicBool>,
    runtime_status: Arc<RwLock<ClipsRuntimeStatus>>,
    gsi_server: Mutex<Option<GsiHttpServer>>,
    worker_handle: Mutex<Option<JoinHandle<()>>>,
    on_clip: Arc<RwLock<Option<ClipEventCallback>>>,
}

impl ClipCaptureService {
    pub fn new(config: ClipsConfig) -> Result<Self, ClipError> {
        let recorder = Arc::new(FfmpegRecorder::new());
        let remuxer = Arc::new(ClipRemuxer::new(
            config.ffmpeg_path.clone(),
            config.output_clips_dir.clone(),
        ));
        Self::with_backends(config, recorder, remuxer)
    }

    pub fn with_backends(
        config: ClipsConfig,
        recorder: Arc<dyn RecorderBackend>,
        remuxer: Arc<dyn RemuxBackend>,
    ) -> Result<Self, ClipError> {
        config.validate().map_err(ClipError::InvalidConfig)?;
        let ring_buffer = RingBuffer::new(
            config.temp_buffer_dir.clone(),
            config.effective_wrap_count(),
            Duration::from_millis(config.segment_settle_grace_ms),
        );
        let live_config = Arc::new(RwLock::new(config.clone()));
        Ok(Self {
            config,
            live_config,
            config_revision: Arc::new(AtomicU64::new(0)),
            recorder,
            remuxer,
            ring_buffer,
            running: Arc::new(AtomicBool::new(false)),
            runtime_status: Arc::new(RwLock::new(ClipsRuntimeStatus::Stopped)),
            gsi_server: Mutex::new(None),
            worker_handle: Mutex::new(None),
            on_clip: Arc::new(RwLock::new(None)),
        })
    }

    pub fn config(&self) -> &ClipsConfig {
        &self.config
    }

    pub fn update_live_rules(&self, updated: ClipsConfig) {
        if let Ok(mut guard) = self.live_config.write() {
            *guard = updated;
            self.config_revision.fetch_add(1, Ordering::SeqCst);
        }
    }

    pub fn runtime_status(&self) -> ClipsRuntimeStatus {
        self.runtime_status
            .read()
            .map(|g| g.clone())
            .unwrap_or(ClipsRuntimeStatus::Stopped)
    }

    pub fn set_on_clip<F>(&self, cb: F)
    where
        F: Fn(RemuxReport) + Send + Sync + 'static,
    {
        if let Ok(mut guard) = self.on_clip.write() {
            *guard = Some(Arc::new(cb));
        }
    }

    pub fn install_gsi_cfg(&self, cs2_cfg_dir: Option<&Path>) -> Result<PathBuf, ClipError> {
        install_gsi_cfg(&self.config, cs2_cfg_dir)
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn bound_gsi_addr(&self) -> Option<SocketAddr> {
        self.gsi_server
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(GsiHttpServer::bound_addr))
    }

    pub fn start(&self) -> Result<(), ClipError> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }

        if let Err(err) = self.recorder.start(&self.config) {
            if let Ok(mut status) = self.runtime_status.write() {
                *status = ClipsRuntimeStatus::Error(err.to_string());
            }
            self.running.store(false, Ordering::SeqCst);
            return Err(err);
        }

        let (tx, rx) = mpsc::channel::<GsiPayload>();
        let server = match GsiHttpServer::start(
            &self.config.gsi_host,
            self.config.gsi_port,
            self.config.normalized_endpoint_path(),
            self.config.gsi_auth_token.clone(),
            tx,
        ) {
            Ok(srv) => srv,
            Err(err) => {
                self.recorder.stop();
                if let Ok(mut status) = self.runtime_status.write() {
                    *status = ClipsRuntimeStatus::Error(err.to_string());
                }
                self.running.store(false, Ordering::SeqCst);
                return Err(err);
            }
        };

        if let Ok(mut guard) = self.gsi_server.lock() {
            *guard = Some(server);
        }

        let running_ref = Arc::clone(&self.running);
        let recorder_ref = Arc::clone(&self.recorder);
        let remuxer_ref = Arc::clone(&self.remuxer);
        let on_clip_ref = Arc::clone(&self.on_clip);
        let status_ref = Arc::clone(&self.runtime_status);
        let live_cfg_ref = Arc::clone(&self.live_config);
        let cfg_rev_ref = Arc::clone(&self.config_revision);
        let ring_buffer = self.ring_buffer.clone();
        let initial_cfg = self
            .live_config
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| self.config.clone());
        let initial_rev = self.config_revision.load(Ordering::SeqCst);

        let spawn_res = std::thread::Builder::new()
            .name("counterrush-clips-orchestrator".into())
            .spawn(move || {
                let mut tracker = GsiTracker::from_config(&initial_cfg);
                let mut pre_kill_dur = Duration::from_secs(initial_cfg.pre_kill_secs);
                let mut post_kill_delay = Duration::from_secs(initial_cfg.post_kill_delay_secs);
                let mut multi_kill_window = Duration::from_secs(initial_cfg.multi_kill_window_secs);
                let mut min_kills = initial_cfg.min_kills_per_clip;
                let segment_duration =
                    Duration::from_secs(u64::from(initial_cfg.segment_duration_secs.max(1)));
                let rollover_timeout =
                    Duration::from_secs(u64::from(initial_cfg.segment_duration_secs).saturating_add(2));
                let mut seen_rev = initial_rev;
                let mut aggregator = MultiKillAggregator::with_min_kills(
                    post_kill_delay,
                    multi_kill_window,
                    min_kills,
                );

                while running_ref.load(Ordering::SeqCst) {
                    let current_rev = cfg_rev_ref.load(Ordering::SeqCst);
                    if current_rev != seen_rev {
                        seen_rev = current_rev;
                        if let Ok(latest) = live_cfg_ref.read() {
                            tracker.update_rules_from_config(&latest);
                            pre_kill_dur = Duration::from_secs(latest.pre_kill_secs);
                            post_kill_delay = Duration::from_secs(latest.post_kill_delay_secs);
                            multi_kill_window = Duration::from_secs(latest.multi_kill_window_secs);
                            min_kills = latest.min_kills_per_clip;
                            aggregator.update_timing(post_kill_delay, multi_kill_window, min_kills);
                        }
                    }

                    let dispatch_clip = |trigger: ClipTriggerEvent| {
                        if !running_ref.load(Ordering::SeqCst) {
                            return;
                        }
                        let recorder_active = recorder_ref.is_running();
                        if recorder_active {
                            ring_buffer.wait_for_active_segment_close(rollover_timeout, &running_ref);
                        }
                        if !running_ref.load(Ordering::SeqCst) {
                            return;
                        }
                        let window = match (trigger.first_kill_time, trigger.last_kill_time) {
                            (Some(first), Some(last)) => {
                                let start = first
                                    .checked_sub(pre_kill_dur)
                                    .unwrap_or(SystemTime::UNIX_EPOCH);
                                let end = last + post_kill_delay + segment_duration;
                                Some((start, end))
                            }
                            _ => None,
                        };
                        let staged = match ring_buffer.snapshot_ready_segments_for_window(
                            recorder_ref.is_running(),
                            window,
                            segment_duration,
                        ) {
                            Ok(s) => s,
                            Err(err) => {
                                eprintln!(
                                    "[Clips] Sem segmentos prontos para gatilho '{}': {err}",
                                    trigger.reason_label
                                );
                                return;
                            }
                        };
                        match remuxer_ref.remux(&staged, &trigger) {
                            Ok(report) => {
                                eprintln!("{}", format_remux_log(&report));
                                if let Ok(guard) = on_clip_ref.read() {
                                    if let Some(cb) = guard.as_ref() {
                                        cb(report);
                                    }
                                }
                            }
                            Err(err) => {
                                eprintln!(
                                    "[Clips] Falha ao remuxar clip '{}': {err}",
                                    trigger.reason_label
                                );
                            }
                        }
                    };

                    let max_wait = Duration::from_millis(200);
                    let wait = aggregator
                        .next_deadline()
                        .map(|deadline| deadline.saturating_duration_since(Instant::now()).min(max_wait))
                        .unwrap_or(max_wait);

                    match rx.recv_timeout(wait) {
                        Ok(payload) => {
                            if let Some(kill_evt) = tracker.process(&payload) {
                                if let Some(flushed) = aggregator.on_kill(kill_evt, Instant::now())
                                {
                                    dispatch_clip(flushed);
                                }
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }

                    if let Some(ready) = aggregator.poll_ready(Instant::now()) {
                        dispatch_clip(ready);
                    }
                }

                if let Ok(mut status) = status_ref.write() {
                    if matches!(*status, ClipsRuntimeStatus::Running) {
                        *status = ClipsRuntimeStatus::Stopped;
                    }
                }
            });

        match spawn_res {
            Ok(handle) => {
                if let Ok(mut status) = self.runtime_status.write() {
                    *status = ClipsRuntimeStatus::Running;
                }
                if let Ok(mut guard) = self.worker_handle.lock() {
                    *guard = Some(handle);
                }
                Ok(())
            }
            Err(err) => {
                if let Ok(mut guard) = self.gsi_server.lock() {
                    if let Some(srv) = guard.take() {
                        srv.stop();
                    }
                }
                self.recorder.stop();
                if let Ok(mut status) = self.runtime_status.write() {
                    *status = ClipsRuntimeStatus::Error(err.to_string());
                }
                self.running.store(false, Ordering::SeqCst);
                Err(ClipError::GsiServer(format!(
                    "Falha ao iniciar thread orquestradora de clips: {err}"
                )))
            }
        }
    }

    pub fn stop(&self) {
        if !self.running.swap(false, Ordering::SeqCst) {
            return;
        }
        if let Ok(mut guard) = self.gsi_server.lock() {
            if let Some(srv) = guard.take() {
                srv.stop();
            }
        }
        if let Ok(mut guard) = self.worker_handle.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
        self.recorder.stop();
        if let Ok(mut status) = self.runtime_status.write() {
            *status = ClipsRuntimeStatus::Stopped;
        }
    }
}

impl Drop for ClipCaptureService {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    struct MockRecorder {
        started: AtomicBool,
        stopped: AtomicBool,
    }

    impl RecorderBackend for MockRecorder {
        fn start(&self, _config: &ClipsConfig) -> Result<(), ClipError> {
            self.started.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn stop(&self) {
            self.started.store(false, Ordering::SeqCst);
            self.stopped.store(true, Ordering::SeqCst);
        }

        fn is_running(&self) -> bool {
            self.started.load(Ordering::SeqCst)
        }
    }

    struct MockRemuxer {
        output_dir: PathBuf,
        observed_staging_dirs: Mutex<Vec<PathBuf>>,
    }

    impl RemuxBackend for MockRemuxer {
        fn remux(
            &self,
            staged: &StagedSegments,
            trigger: &ClipTriggerEvent,
        ) -> Result<RemuxReport, ClipError> {
            self.observed_staging_dirs
                .lock()
                .unwrap()
                .push(staged.staging_dir.path().to_path_buf());
            Ok(RemuxReport {
                output_path: self.output_dir.join(format!("{}.mp4", trigger.reason_label)),
                segment_count: staged.ordered_segments.len(),
                elapsed_ms: 12,
                trigger_reason: trigger.reason_label.clone(),
            })
        }
    }

    fn post_gsi_json(addr: SocketAddr, body: &str) {
        let mut stream = TcpStream::connect(addr).unwrap();
        let req = format!(
            "POST /gsi HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(req.as_bytes()).unwrap();
        stream.flush().unwrap();
        let mut resp = String::new();
        stream.read_to_string(&mut resp).unwrap();
        assert!(resp.contains("200 OK"), "Resposta inesperada: {resp}");
    }

    #[test]
    fn test_service_e2e_groups_double_kill_and_cleans_staging() {
        let temp = tempfile::tempdir().unwrap();
        let buffer_dir = temp.path().join("buffer");
        let output_dir = temp.path().join("out");
        std::fs::create_dir_all(&buffer_dir).unwrap();
        std::fs::create_dir_all(&output_dir).unwrap();

        std::fs::write(buffer_dir.join("seg_000.ts"), b"ts-chunk-0").unwrap();
        std::fs::write(buffer_dir.join("seg_001.ts"), b"ts-chunk-1").unwrap();
        std::fs::write(buffer_dir.join("seg_002.ts"), b"ts-chunk-2").unwrap();
        std::thread::sleep(Duration::from_millis(50));

        let ephemeral_port = {
            let probe = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
            probe.local_addr().unwrap().port()
        };

        let mut cfg = ClipsConfig::default();
        cfg.gsi_port = ephemeral_port;
        cfg.temp_buffer_dir = buffer_dir.clone();
        cfg.output_clips_dir = output_dir.clone();
        cfg.post_kill_delay_secs = 1;
        cfg.multi_kill_window_secs = 5;
        cfg.segment_duration_secs = 1;
        cfg.segment_settle_grace_ms = 20;
        cfg.pre_kill_secs = 15;
        cfg.min_kills_per_clip = 2;

        let recorder = Arc::new(MockRecorder {
            started: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
        });
        let remuxer = Arc::new(MockRemuxer {
            output_dir: output_dir.clone(),
            observed_staging_dirs: Mutex::new(Vec::new()),
        });

        let service = ClipCaptureService::with_backends(
            cfg,
            Arc::clone(&recorder) as Arc<dyn RecorderBackend>,
            Arc::clone(&remuxer) as Arc<dyn RemuxBackend>,
        )
        .unwrap();

        let (done_tx, done_rx) = mpsc::channel();
        service.set_on_clip(move |report| {
            let _ = done_tx.send(report);
        });

        service.start().unwrap();
        assert!(recorder.is_running());
        assert_eq!(service.runtime_status(), ClipsRuntimeStatus::Running);
        let addr = service.bound_gsi_addr().unwrap();

        post_gsi_json(
            addr,
            r#"{"provider":{"steamid":"77"},"map":{"name":"de_mirage","phase":"live","round":5},"round":{"phase":"live"},"player":{"steamid":"77","activity":"playing","state":{"round_kills":0,"round_killhs":0}}}"#,
        );
        post_gsi_json(
            addr,
            r#"{"provider":{"steamid":"77"},"map":{"name":"de_mirage","phase":"live","round":5},"round":{"phase":"live"},"player":{"steamid":"77","activity":"playing","state":{"round_kills":1,"round_killhs":0}}}"#,
        );
        std::thread::sleep(Duration::from_millis(300));
        post_gsi_json(
            addr,
            r#"{"provider":{"steamid":"77"},"map":{"name":"de_mirage","phase":"live","round":5},"round":{"phase":"live"},"player":{"steamid":"77","activity":"playing","state":{"round_kills":2,"round_killhs":1}}}"#,
        );

        let report = done_rx.recv_timeout(Duration::from_secs(4)).unwrap();
        assert_eq!(report.trigger_reason, "2k_hs");
        assert_eq!(report.segment_count, 2);
        assert!(done_rx.recv_timeout(Duration::from_millis(400)).is_err());

        let staging_dirs = remuxer.observed_staging_dirs.lock().unwrap().clone();
        assert_eq!(staging_dirs.len(), 1);
        assert!(!staging_dirs[0].exists());

        service.stop();
        assert!(recorder.stopped.load(Ordering::SeqCst));
        assert_eq!(service.runtime_status(), ClipsRuntimeStatus::Stopped);
    }
}
