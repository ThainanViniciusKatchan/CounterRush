use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use counterrush_core::{
    delete_saved_clip, format_bytes_human, install_gsi_cfg, is_gsi_cfg_installed_and_current,
    normalize_weapon_id, probe_ffmpeg_resolved, resolve_clips_config_path,
    resolve_effective_encoder, scan_saved_clips, tweaks, windows_api, ClipCaptureService,
    ClipLibraryItem, ClipsConfig, FfmpegCapabilities, HardwareEncoder, CS2_WEAPONS,
};
use counterrush_core::tweaks::Tweak;
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel, Weak};

use crate::i18n::{self, UiLanguage};
use crate::{ClipGridCell, ClipGridRow, ClipItemRow, ClipsState, MainWindow, WeaponChipItem};

const AUTO_START_WINDOW_WAIT_MAX: Duration = Duration::from_secs(45);
const AUTO_START_POST_WINDOW_STABILIZE: Duration = Duration::from_secs(6);
const AUTO_START_POLL_STEP: Duration = Duration::from_millis(250);
const AUTO_STOP_CONFIRM_DELAY: Duration = Duration::from_millis(1200);

const RIFLE_IDS: &[&str] = &[
    "weapon_ak47",
    "weapon_m4a1_silencer",
    "weapon_m4a1",
    "weapon_awp",
    "weapon_ssg08",
    "weapon_famas",
];
const TACTICAL_IDS: &[&str] = &[
    "weapon_galilar",
    "weapon_aug",
    "weapon_sg556",
    "weapon_nova",
    "weapon_xm1014",
    "weapon_knife",
];
const PISTOL_IDS: &[&str] = &[
    "weapon_deagle",
    "weapon_usp_silencer",
    "weapon_glock",
    "weapon_p250",
    "weapon_fiveseven",
    "weapon_tec9",
];
const EXTRA_IDS: &[&str] = &[
    "weapon_cz75a",
    "weapon_revolver",
    "weapon_mp9",
    "weapon_mac10",
    "weapon_p90",
    "weapon_ump45",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingRestartAction {
    StartRecorder,
    InstallGsi,
    EnableOneTap { prev_headshot_only: bool },
}

#[derive(Clone, Default)]
struct ServiceLifecycle {
    op_lock: Arc<Mutex<()>>,
    generation: Arc<AtomicU64>,
}

impl ServiceLifecycle {
    fn bump(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn is_current(&self, gen: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == gen
    }
}

#[derive(Default)]
struct LibrarySelectionState {
    items: Vec<ClipLibraryItem>,
    total_size_bytes: u64,
    selected: HashSet<String>,
}

impl LibrarySelectionState {
    fn replace_items(&mut self, items: Vec<ClipLibraryItem>, total_size_bytes: u64) {
        self.items = items;
        self.total_size_bytes = total_size_bytes;
        let present: HashSet<&str> = self.items.iter().map(|i| i.file_name.as_str()).collect();
        self.selected.retain(|name| present.contains(name.as_str()));
    }

    fn toggle(&mut self, file_name: &str) {
        if !self.selected.remove(file_name)
            && self.items.iter().any(|i| i.file_name == file_name)
        {
            self.selected.insert(file_name.to_string());
        }
    }

    fn toggle_all(&mut self) {
        if !self.items.is_empty() && self.selected.len() == self.items.len() {
            self.selected.clear();
        } else {
            self.selected = self.items.iter().map(|i| i.file_name.clone()).collect();
        }
    }

    fn clear_selection(&mut self) {
        self.selected.clear();
    }

    fn selected_sorted(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .items
            .iter()
            .filter(|i| self.selected.contains(&i.file_name))
            .map(|i| i.file_name.clone())
            .collect();
        names.sort();
        names
    }
}

#[derive(Clone)]
pub struct ClipsController {
    config: Arc<Mutex<ClipsConfig>>,
    service: Arc<Mutex<Option<Arc<ClipCaptureService>>>>,
    lifecycle: ServiceLifecycle,
    auto_started: Arc<AtomicBool>,
    auto_start_pending: Arc<AtomicBool>,
    gsi_updated_while_cs2_running: Arc<AtomicBool>,
    weapon_manual_empty: Arc<AtomicBool>,
    last_caps: Arc<Mutex<Option<FfmpegCapabilities>>>,
    library: Arc<Mutex<LibrarySelectionState>>,
}

impl ClipsController {
    pub fn set_view_mode(&self, ui: &MainWindow, is_grid_view: bool) {
        let st = ui.global::<ClipsState>();
        if st.get_is_grid_view() != is_grid_view {
            st.set_is_grid_view(is_grid_view);
        }
    }

    pub fn stop_service(&self) {
        self.auto_started.store(false, Ordering::SeqCst);
        self.auto_start_pending.store(false, Ordering::SeqCst);
        let _ = self.lifecycle.bump();
        let _op = self.lifecycle.op_lock.lock();
        if let Ok(mut guard) = self.service.lock() {
            if let Some(svc) = guard.take() {
                svc.stop();
            }
        }
    }

    pub fn refresh_for_language(&self, ui: &MainWindow, lang: UiLanguage) {
        let manual_empty = self.weapon_manual_empty.load(Ordering::SeqCst);
        if let Ok(cfg) = self.config.lock() {
            sync_config_to_ui(ui, &cfg, lang, manual_empty);
            refresh_library_into_ui(ui, &cfg, &self.library, lang);
            if let Ok(caps_guard) = self.last_caps.lock() {
                if let Some(caps) = caps_guard.as_ref() {
                    sync_encoder_and_capture_hints(ui, &cfg, caps, lang);
                }
            }
        }
        let running = self
            .service
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.is_running()))
            .unwrap_or(false);
        let st = ui.global::<ClipsState>();
        let status_code = if running {
            1
        } else if !st.get_runtime_error().is_empty() {
            2
        } else {
            0
        };
        st.set_runtime_status(status_code);
        st.set_runtime_status_label(i18n::clips_status_label(lang, status_code).into());
    }

    pub fn refresh_library_ui(&self, ui: &MainWindow) {
        let lang = current_language(ui);
        if let Ok(cfg) = self.config.lock() {
            refresh_library_into_ui(ui, &cfg, &self.library, lang);
        }
    }

    pub fn on_cs2_running_changed(&self, weak: &Weak<MainWindow>, cs2_running: bool) {
        if !cs2_running {
            self.gsi_updated_while_cs2_running.store(false, Ordering::SeqCst);
            let was_pending = self.auto_start_pending.swap(false, Ordering::SeqCst);
            let was_auto_started = self.auto_started.swap(false, Ordering::SeqCst);
            if was_pending && !was_auto_started {
                let _ = self.lifecycle.bump();
            }
            if was_auto_started {
                let stop_gen = self.lifecycle.bump();
                let weak_stop = weak.clone();
                let svc_ref = Arc::clone(&self.service);
                let lifecycle = self.lifecycle.clone();
                let auto_ref = Arc::clone(&self.auto_started);
                std::thread::spawn(move || {
                    let step = Duration::from_millis(100);
                    let mut waited = Duration::ZERO;
                    while waited < AUTO_STOP_CONFIRM_DELAY {
                        if !lifecycle.is_current(stop_gen) || auto_ref.load(Ordering::SeqCst) {
                            return;
                        }
                        std::thread::sleep(step);
                        waited += step;
                    }
                    if !lifecycle.is_current(stop_gen)
                        || auto_ref.load(Ordering::SeqCst)
                        || windows_api::is_cs2_process_running_win32().unwrap_or(false)
                    {
                        return;
                    }
                    stop_service_with_generation(weak_stop, svc_ref, lifecycle, stop_gen);
                });
            }
            return;
        }

        schedule_auto_start_for_cs2(
            weak.clone(),
            Arc::clone(&self.config),
            Arc::clone(&self.service),
            self.lifecycle.clone(),
            Arc::clone(&self.library),
            Arc::clone(&self.auto_started),
            Arc::clone(&self.auto_start_pending),
            AUTO_START_POST_WINDOW_STABILIZE,
        );
    }
}

fn current_language(ui: &MainWindow) -> UiLanguage {
    UiLanguage::from_code(ui.get_active_language().as_str())
}

fn post_ui<F: FnOnce(&MainWindow) + Send + 'static>(weak: &Weak<MainWindow>, f: F) {
    let weak = weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            f(&ui);
        }
    });
}

fn encoder_to_index(encoder: HardwareEncoder) -> i32 {
    match encoder {
        HardwareEncoder::Nvenc => 0,
        HardwareEncoder::Amf => 1,
        HardwareEncoder::Qsv => 2,
    }
}

fn index_to_encoder(idx: i32) -> HardwareEncoder {
    match idx {
        1 => HardwareEncoder::Amf,
        2 => HardwareEncoder::Qsv,
        _ => HardwareEncoder::Nvenc,
    }
}

fn resolution_to_index(w: u32, h: u32) -> i32 {
    match (w, h) {
        (0, 0) => 0,
        (1280, 720) => 2,
        (2560, 1440) => 3,
        _ => 1,
    }
}

fn index_to_resolution(idx: i32) -> (u32, u32) {
    match idx {
        0 => (0, 0),
        2 => (1280, 720),
        3 => (2560, 1440),
        _ => (1920, 1080),
    }
}

fn all_known_weapon_ids() -> Vec<String> {
    CS2_WEAPONS.iter().map(|w| w.id.to_string()).collect()
}

fn normalize_allowed_weapons_in_place(allowed: &mut Vec<String>) {
    let mut normalized = Vec::with_capacity(allowed.len());
    for raw in allowed.iter() {
        let id = normalize_weapon_id(raw);
        if !id.is_empty() && !normalized.contains(&id) {
            normalized.push(id);
        }
    }
    let covers_all = CS2_WEAPONS
        .iter()
        .all(|w| normalized.iter().any(|id| id == w.id));
    if covers_all {
        allowed.clear();
    } else {
        *allowed = normalized;
    }
}

fn build_weapon_group(
    ids: &[&str],
    allowed: &[String],
    all_active: bool,
    manual_empty: bool,
    lang: UiLanguage,
) -> ModelRc<WeaponChipItem> {
    let mut rows = Vec::with_capacity(ids.len());
    for id in ids {
        let info = CS2_WEAPONS.iter().find(|w| w.id == *id);
        let label = match (*id, info) {
            ("weapon_knife", _) => i18n::clips_knife_label(lang).to_string(),
            (_, Some(w)) => w.display_name.to_string(),
            (_, None) => (*id).to_string(),
        };
        let selected = if manual_empty {
            false
        } else if all_active {
            true
        } else {
            allowed.iter().any(|a| normalize_weapon_id(a) == *id)
        };
        rows.push(WeaponChipItem {
            id: (*id).into(),
            label: label.into(),
            selected,
        });
    }
    ModelRc::new(VecModel::from(rows))
}

fn sync_weapon_groups(ui: &MainWindow, cfg: &ClipsConfig, manual_empty: bool, lang: UiLanguage) {
    let all_active = !manual_empty && cfg.allowed_weapons.is_empty();
    let st = ui.global::<ClipsState>();
    st.set_filter_all_weapons(all_active);
    st.set_rifle_weapons(build_weapon_group(
        RIFLE_IDS,
        &cfg.allowed_weapons,
        all_active,
        manual_empty,
        lang,
    ));
    st.set_tactical_weapons(build_weapon_group(
        TACTICAL_IDS,
        &cfg.allowed_weapons,
        all_active,
        manual_empty,
        lang,
    ));
    st.set_pistol_weapons(build_weapon_group(
        PISTOL_IDS,
        &cfg.allowed_weapons,
        all_active,
        manual_empty,
        lang,
    ));
    st.set_extra_weapons(build_weapon_group(
        EXTRA_IDS,
        &cfg.allowed_weapons,
        all_active,
        manual_empty,
        lang,
    ));
}

fn sync_window_summary(ui: &MainWindow, cfg: &ClipsConfig, lang: UiLanguage) {
    let wrap = cfg.effective_wrap_count();
    let total_buf_secs = u64::from(wrap) * u64::from(cfg.segment_duration_secs);
    let est_clip_secs = cfg.pre_kill_secs + cfg.post_kill_delay_secs;
    ui.global::<ClipsState>().set_effective_buffer_segments(wrap as i32);
    ui.global::<ClipsState>().set_window_summary_text(
        i18n::clips_window_summary(lang, est_clip_secs, wrap, cfg.segment_duration_secs, total_buf_secs)
            .into(),
    );
}

fn sync_encoder_and_capture_hints(
    ui: &MainWindow,
    cfg: &ClipsConfig,
    caps: &FfmpegCapabilities,
    lang: UiLanguage,
) {
    let st = ui.global::<ClipsState>();
    let effective = resolve_effective_encoder(cfg, caps);
    let gpu = caps.detected_gpu_name.as_deref().unwrap_or("GPU");
    if cfg.encoder_auto {
        st.set_detected_encoder_label(
            i18n::clips_auto_encoder_label(lang, gpu, effective.ffmpeg_name()).into(),
        );
    } else {
        st.set_detected_encoder_label("".into());
    }

    let dpi_disables_fso = matches!(
        tweaks::Cs2DpiOptimizationTweak.status(),
        Ok(tweaks::TweakStatus::Applied)
    );
    let hint = if dpi_disables_fso {
        i18n::clips_capture_mode_ddagrab_fse_warning(lang)
    } else {
        i18n::clips_capture_mode_ddagrab_ok(lang)
    };
    st.set_capture_mode_hint(hint.into());
}

fn sync_config_to_ui(ui: &MainWindow, cfg: &ClipsConfig, lang: UiLanguage, manual_empty: bool) {
    let st = ui.global::<ClipsState>();
    st.set_recorder_enabled(cfg.enabled);
    st.set_auto_record_on_cs2_launch(cfg.auto_record_on_cs2_launch);
    st.set_output_dir_text(cfg.output_clips_dir.to_string_lossy().into_owned().into());
    st.set_min_kills(cfg.min_kills_per_clip.clamp(1, 5) as i32);
    st.set_headshot_only(cfg.headshot_only);
    st.set_one_tap_only(cfg.one_tap_only);
    st.set_pre_kill_secs(cfg.pre_kill_secs.clamp(3, 120) as i32);
    st.set_post_kill_secs(cfg.post_kill_delay_secs.clamp(1, 30) as i32);
    st.set_multi_kill_window_secs(cfg.multi_kill_window_secs.clamp(0, 60) as i32);
    st.set_segment_duration_secs(cfg.segment_duration_secs.max(1) as i32);
    st.set_encoder_auto(cfg.encoder_auto);
    st.set_encoder_index(encoder_to_index(cfg.encoder));
    st.set_resolution_index(resolution_to_index(cfg.width, cfg.height));
    st.set_fps_value(cfg.fps as i32);
    st.set_bitrate_kbps(cfg.bitrate_kbps as i32);
    st.set_ffmpeg_path_text(cfg.ffmpeg_path.clone().into());
    sync_weapon_groups(ui, cfg, manual_empty, lang);
    sync_window_summary(ui, cfg, lang);
}

fn empty_grid_cell() -> ClipGridCell {
    ClipGridCell {
        present: false,
        item: ClipItemRow::default(),
    }
}

fn build_clip_grid_rows(rows: &[ClipItemRow]) -> Vec<ClipGridRow> {
    let mut grid = Vec::with_capacity(rows.len().div_ceil(3));
    for chunk in rows.chunks(3) {
        let cell_at = |idx: usize| -> ClipGridCell {
            chunk
                .get(idx)
                .cloned()
                .map(|item| ClipGridCell { present: true, item })
                .unwrap_or_else(empty_grid_cell)
        };
        grid.push(ClipGridRow {
            cell_0: cell_at(0),
            cell_1: cell_at(1),
            cell_2: cell_at(2),
        });
    }
    grid
}

fn sync_library_models(ui: &MainWindow, lib: &LibrarySelectionState, lang: UiLanguage) {
    let rows: Vec<ClipItemRow> = lib
        .items
        .iter()
        .map(|item| {
            let title = if !item.map_name.is_empty() && !item.reason_label.is_empty() {
                format!("{} — {}", item.map_name, item.reason_label)
            } else {
                item.file_name.clone()
            };
            ClipItemRow {
                file_name: item.file_name.clone().into(),
                title: title.into(),
                map_label: item.map_name.clone().into(),
                reason_label: item.reason_label.clone().into(),
                weapon_label: item.weapon_label.clone().into(),
                created_display: item.created_display.clone().into(),
                size_display: format_bytes_human(item.size_bytes).into(),
                selected: lib.selected.contains(&item.file_name),
            }
        })
        .collect();
    let total = rows.len();
    let selected_count = lib.selected.len();
    let grid_rows = build_clip_grid_rows(&rows);
    let st = ui.global::<ClipsState>();
    st.set_clips(ModelRc::new(VecModel::from(rows)));
    st.set_clip_grid_rows(ModelRc::new(VecModel::from(grid_rows)));
    st.set_selected_count(selected_count as i32);
    st.set_all_clips_selected(total > 0 && selected_count == total);
    st.set_selection_summary_text(if selected_count > 0 {
        i18n::clips_selection_summary(lang, selected_count, total).into()
    } else {
        "".into()
    });
    if st.get_pending_delete_count() > 0 {
        st.set_pending_delete_count(selected_count as i32);
    }
    st.set_library_summary_text(
        i18n::clips_library_summary(lang, total, &format_bytes_human(lib.total_size_bytes)).into(),
    );
}

fn refresh_library_into_ui(
    ui: &MainWindow,
    cfg: &ClipsConfig,
    library: &Arc<Mutex<LibrarySelectionState>>,
    lang: UiLanguage,
) {
    let summary = scan_saved_clips(&cfg.output_clips_dir);
    if let Ok(mut lib) = library.lock() {
        lib.replace_items(summary.items, summary.total_size_bytes);
        sync_library_models(ui, &lib, lang);
    }
}

fn show_feedback(ui: &MainWindow, timer: &Rc<Timer>, msg: String, is_error: bool) {
    let st = ui.global::<ClipsState>();
    st.set_feedback_is_error(is_error);
    st.set_feedback_message(msg.clone().into());
    ui.set_status_message(msg.into());
    let weak = ui.as_weak();
    timer.start(
        TimerMode::SingleShot,
        std::time::Duration::from_secs(3),
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.global::<ClipsState>().set_feedback_message("".into());
            }
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn auto_save_config(
    ui: &MainWindow,
    prev_cfg: &ClipsConfig,
    new_cfg: &ClipsConfig,
    config_path: &PathBuf,
    service_slot: &Arc<Mutex<Option<Arc<ClipCaptureService>>>>,
    config_arc: &Arc<Mutex<ClipsConfig>>,
    lifecycle: &ServiceLifecycle,
    library: &Arc<Mutex<LibrarySelectionState>>,
    timer: &Rc<Timer>,
    custom_message: Option<String>,
) {
    let lang = current_language(ui);
    if let Err(err) = new_cfg.validate() {
        show_feedback(ui, timer, err, true);
        return;
    }
    if let Err(err) = new_cfg.save_to_file(config_path) {
        show_feedback(ui, timer, err.to_string(), true);
        return;
    }

    if prev_cfg.output_clips_dir != new_cfg.output_clips_dir {
        if let Ok(mut lib) = library.lock() {
            lib.clear_selection();
        }
        let st = ui.global::<ClipsState>();
        st.set_pending_delete_file("".into());
        st.set_pending_delete_count(0);
        refresh_library_into_ui(ui, new_cfg, library, lang);
    }

    let running_service = service_slot
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .filter(|s| s.is_running());

    if let Some(svc) = running_service {
        if prev_cfg.requires_recorder_restart(new_cfg) {
            let msg = custom_message
                .unwrap_or_else(|| i18n::clips_config_saved_restarting(lang).to_string());
            show_feedback(ui, timer, msg, false);
            start_service_async(
                ui.as_weak(),
                new_cfg.clone(),
                Arc::clone(service_slot),
                Arc::clone(config_arc),
                lifecycle.clone(),
                Arc::clone(library),
            );
        } else {
            svc.update_live_rules(new_cfg.clone());
            let msg = custom_message
                .unwrap_or_else(|| i18n::clips_config_auto_saved(lang).to_string());
            show_feedback(ui, timer, msg, false);
        }
    } else {
        let msg = custom_message
            .unwrap_or_else(|| i18n::clips_config_auto_saved(lang).to_string());
        show_feedback(ui, timer, msg, false);
    }
}

#[allow(clippy::too_many_arguments)]
fn schedule_auto_start_for_cs2(
    weak: Weak<MainWindow>,
    config_arc: Arc<Mutex<ClipsConfig>>,
    service_slot: Arc<Mutex<Option<Arc<ClipCaptureService>>>>,
    lifecycle: ServiceLifecycle,
    library: Arc<Mutex<LibrarySelectionState>>,
    auto_started: Arc<AtomicBool>,
    auto_start_pending: Arc<AtomicBool>,
    stabilize_delay: Duration,
) {
    let should_start = config_arc
        .lock()
        .map(|g| g.auto_record_on_cs2_launch)
        .unwrap_or(false);
    if !should_start {
        return;
    }

    let already_running = service_slot
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.is_running()))
        .unwrap_or(false);
    if already_running || auto_start_pending.swap(true, Ordering::SeqCst) {
        return;
    }

    let wait_gen = lifecycle.bump();
    let pending_on_err = Arc::clone(&auto_start_pending);
    if std::thread::Builder::new()
        .name("counterrush-clips-auto-start".into())
        .spawn(move || {
            let still_valid = || {
                lifecycle.is_current(wait_gen)
                    && windows_api::is_cs2_process_running_win32().unwrap_or(false)
                    && config_arc
                        .lock()
                        .map(|g| g.auto_record_on_cs2_launch)
                        .unwrap_or(false)
            };

            let window_deadline = Instant::now() + AUTO_START_WINDOW_WAIT_MAX;
            while Instant::now() < window_deadline {
                if !still_valid() {
                    auto_start_pending.store(false, Ordering::SeqCst);
                    return;
                }
                if windows_api::is_cs2_window_ready_win32() {
                    break;
                }
                std::thread::sleep(AUTO_START_POLL_STEP);
            }

            let mut stabilized = Duration::ZERO;
            while stabilized < stabilize_delay {
                if !still_valid() {
                    auto_start_pending.store(false, Ordering::SeqCst);
                    return;
                }
                std::thread::sleep(AUTO_START_POLL_STEP);
                stabilized += AUTO_START_POLL_STEP;
            }

            if !still_valid() {
                auto_start_pending.store(false, Ordering::SeqCst);
                return;
            }

            let cfg_snapshot = match config_arc.lock() {
                Ok(g) => g.clone(),
                Err(_) => {
                    auto_start_pending.store(false, Ordering::SeqCst);
                    return;
                }
            };

            let already_active = service_slot
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|s| s.is_running()))
                .unwrap_or(false);
            if already_active {
                auto_start_pending.store(false, Ordering::SeqCst);
                return;
            }

            if !is_gsi_cfg_installed_and_current(&cfg_snapshot, None) {
                let _ = install_gsi_cfg(&cfg_snapshot, None);
            }

            auto_start_pending.store(false, Ordering::SeqCst);
            auto_started.store(true, Ordering::SeqCst);
            start_service_with_generation(
                weak,
                cfg_snapshot,
                service_slot,
                config_arc,
                lifecycle,
                library,
                wait_gen,
            );
        })
        .is_err()
    {
        pending_on_err.store(false, Ordering::SeqCst);
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_ffmpeg_probe(
    weak: Weak<MainWindow>,
    configured_path: String,
    config_arc: Arc<Mutex<ClipsConfig>>,
    config_path: PathBuf,
    service_slot: Arc<Mutex<Option<Arc<ClipCaptureService>>>>,
    lifecycle: ServiceLifecycle,
    library: Arc<Mutex<LibrarySelectionState>>,
    auto_started: Arc<AtomicBool>,
    auto_start_pending: Arc<AtomicBool>,
    last_caps: Arc<Mutex<Option<FfmpegCapabilities>>>,
    start_if_enabled_after_probe: bool,
) {
    post_ui(&weak, |ui| {
        ui.global::<ClipsState>().set_is_checking_ffmpeg(true);
    });
    std::thread::spawn(move || {
        let result = probe_ffmpeg_resolved(&configured_path);
        post_ui(&weak, move |ui| {
            let lang = current_language(ui);
            let st = ui.global::<ClipsState>();
            st.set_is_checking_ffmpeg(false);
            match result {
                Ok((resolved, caps)) => {
                    let has_any_working = !caps.working_hw_encoders.is_empty()
                        || !caps.available_hw_encoders.is_empty();
                    let capture_ok = caps.has_ddagrab;
                    st.set_ffmpeg_available(capture_ok && has_any_working);

                    let encs_list = if !caps.working_hw_encoders.is_empty() {
                        caps.working_hw_encoders
                            .iter()
                            .map(|e| e.ffmpeg_name())
                            .collect::<Vec<_>>()
                            .join(", ")
                    } else if !caps.available_hw_encoders.is_empty() {
                        caps.available_hw_encoders.join(", ")
                    } else {
                        i18n::clips_no_hw_encoder(lang).to_string()
                    };

                    st.set_ffmpeg_status_text(
                        i18n::clips_ffmpeg_found(lang, &resolved, capture_ok, &encs_list).into(),
                    );

                    let mut restart_with: Option<ClipsConfig> = None;
                    let updated_cfg = if let Ok(mut cfg) = config_arc.lock() {
                        let best = resolve_effective_encoder(&cfg, &caps);
                        if cfg.encoder != best {
                            cfg.encoder = best;
                            let _ = cfg.save_to_file(&config_path);
                            st.set_encoder_index(encoder_to_index(best));
                            let is_running = service_slot
                                .lock()
                                .ok()
                                .and_then(|g| g.as_ref().map(|s| s.is_running()))
                                .unwrap_or(false);
                            if is_running {
                                restart_with = Some(cfg.clone());
                            }
                        }
                        Some(cfg.clone())
                    } else {
                        None
                    };

                    if let Some(cfg) = updated_cfg.as_ref() {
                        sync_encoder_and_capture_hints(ui, cfg, &caps, lang);
                    }
                    if let Ok(mut guard) = last_caps.lock() {
                        *guard = Some(caps);
                    }

                    if let Some(cfg_to_restart) = restart_with {
                        start_service_async(
                            ui.as_weak(),
                            cfg_to_restart,
                            Arc::clone(&service_slot),
                            Arc::clone(&config_arc),
                            lifecycle.clone(),
                            Arc::clone(&library),
                        );
                    } else if start_if_enabled_after_probe {
                        if let Some(cfg) = updated_cfg {
                            let is_running = service_slot
                                .lock()
                                .ok()
                                .and_then(|g| g.as_ref().map(|s| s.is_running()))
                                .unwrap_or(false);
                            if !is_running {
                                if cfg.enabled {
                                    start_service_async(
                                        ui.as_weak(),
                                        cfg,
                                        Arc::clone(&service_slot),
                                        Arc::clone(&config_arc),
                                        lifecycle.clone(),
                                        Arc::clone(&library),
                                    );
                                } else if cfg.auto_record_on_cs2_launch
                                    && windows_api::is_cs2_process_running_win32().unwrap_or(false)
                                {
                                    schedule_auto_start_for_cs2(
                                        ui.as_weak(),
                                        Arc::clone(&config_arc),
                                        Arc::clone(&service_slot),
                                        lifecycle.clone(),
                                        Arc::clone(&library),
                                        Arc::clone(&auto_started),
                                        Arc::clone(&auto_start_pending),
                                        Duration::from_secs(2),
                                    );
                                }
                            }
                        }
                    }
                }
                Err(err) => {
                    st.set_ffmpeg_available(false);
                    st.set_ffmpeg_status_text(err.to_string().into());
                }
            }
        });
    });
}

fn start_service_with_generation(
    weak: Weak<MainWindow>,
    cfg: ClipsConfig,
    service_slot: Arc<Mutex<Option<Arc<ClipCaptureService>>>>,
    config_arc: Arc<Mutex<ClipsConfig>>,
    lifecycle: ServiceLifecycle,
    library: Arc<Mutex<LibrarySelectionState>>,
    expected_gen: u64,
) {
    let _op_guard = match lifecycle.op_lock.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };

    if !lifecycle.is_current(expected_gen) {
        return;
    }

    if let Ok(mut guard) = service_slot.lock() {
        if let Some(old) = guard.take() {
            old.stop();
        }
    }

    let svc = match ClipCaptureService::new(cfg.clone()) {
        Ok(s) => Arc::new(s),
        Err(err) => {
            let err_msg = err.to_string();
            if lifecycle.is_current(expected_gen) {
                post_ui(&weak, move |ui| {
                    let lang = current_language(ui);
                    let st = ui.global::<ClipsState>();
                    st.set_runtime_status(2);
                    st.set_runtime_status_label(i18n::clips_status_label(lang, 2).into());
                    st.set_runtime_error(err_msg.clone().into());
                    st.set_recorder_enabled(false);
                    ui.set_status_message(err_msg.into());
                });
            }
            return;
        }
    };

    let weak_for_clip = weak.clone();
    let cfg_for_clip = Arc::clone(&config_arc);
    let lib_for_clip = Arc::clone(&library);
    svc.set_on_clip(move |report| {
        let clip_name = report
            .output_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let reason = report.trigger_reason.clone();
        let elapsed = report.elapsed_ms;
        let cfg_snapshot = cfg_for_clip.lock().ok().map(|g| g.clone());
        let lib_snapshot = Arc::clone(&lib_for_clip);
        post_ui(&weak_for_clip, move |ui| {
            let lang = current_language(ui);
            if let Some(cfg) = cfg_snapshot.as_ref() {
                refresh_library_into_ui(ui, cfg, &lib_snapshot, lang);
            }
            let msg = i18n::clips_saved_toast(lang, &clip_name, &reason, elapsed);
            ui.set_status_message(msg.clone().into());
            let st = ui.global::<ClipsState>();
            st.set_feedback_is_error(false);
            st.set_feedback_message(msg.into());
        });
    });

    match svc.start() {
        Ok(()) => {
            if !lifecycle.is_current(expected_gen) {
                svc.stop();
                return;
            }
            if let Ok(mut guard) = service_slot.lock() {
                *guard = Some(svc);
            }
            post_ui(&weak, move |ui| {
                let lang = current_language(ui);
                let st = ui.global::<ClipsState>();
                st.set_runtime_status(1);
                st.set_runtime_status_label(i18n::clips_status_label(lang, 1).into());
                st.set_runtime_error("".into());
                st.set_recorder_enabled(true);
                ui.set_status_message(i18n::clips_started_status(lang).into());
            });
        }
        Err(err) => {
            let err_msg = err.to_string();
            if lifecycle.is_current(expected_gen) {
                post_ui(&weak, move |ui| {
                    let lang = current_language(ui);
                    let st = ui.global::<ClipsState>();
                    st.set_runtime_status(2);
                    st.set_runtime_status_label(i18n::clips_status_label(lang, 2).into());
                    st.set_runtime_error(err_msg.clone().into());
                    st.set_recorder_enabled(false);
                    ui.set_status_message(err_msg.into());
                });
            }
        }
    }
}

fn start_service_async(
    weak: Weak<MainWindow>,
    cfg: ClipsConfig,
    service_slot: Arc<Mutex<Option<Arc<ClipCaptureService>>>>,
    config_arc: Arc<Mutex<ClipsConfig>>,
    lifecycle: ServiceLifecycle,
    library: Arc<Mutex<LibrarySelectionState>>,
) {
    let my_gen = lifecycle.bump();
    std::thread::spawn(move || {
        start_service_with_generation(weak, cfg, service_slot, config_arc, lifecycle, library, my_gen);
    });
}

fn stop_service_with_generation(
    weak: Weak<MainWindow>,
    service_slot: Arc<Mutex<Option<Arc<ClipCaptureService>>>>,
    lifecycle: ServiceLifecycle,
    expected_gen: u64,
) {
    let _op_guard = match lifecycle.op_lock.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };

    if !lifecycle.is_current(expected_gen) {
        return;
    }

    if let Ok(mut guard) = service_slot.lock() {
        if let Some(svc) = guard.take() {
            svc.stop();
        }
    }

    if lifecycle.is_current(expected_gen) {
        post_ui(&weak, move |ui| {
            let lang = current_language(ui);
            let st = ui.global::<ClipsState>();
            st.set_runtime_status(0);
            st.set_runtime_status_label(i18n::clips_status_label(lang, 0).into());
            st.set_runtime_error("".into());
            st.set_recorder_enabled(false);
            ui.set_status_message(i18n::clips_stopped_status(lang).into());
        });
    }
}

fn stop_service_async(
    weak: Weak<MainWindow>,
    service_slot: Arc<Mutex<Option<Arc<ClipCaptureService>>>>,
    lifecycle: ServiceLifecycle,
) {
    let my_gen = lifecycle.bump();
    std::thread::spawn(move || {
        stop_service_with_generation(weak, service_slot, lifecycle, my_gen);
    });
}

pub fn wire_clips_view(main_window: &MainWindow, initial_is_grid_view: bool) -> ClipsController {
    let config_path = resolve_clips_config_path();
    let mut initial_cfg = ClipsConfig::load_or_create(&config_path).unwrap_or_default();
    let prev_weapons = initial_cfg.allowed_weapons.clone();
    normalize_allowed_weapons_in_place(&mut initial_cfg.allowed_weapons);
    if initial_cfg.allowed_weapons != prev_weapons {
        let _ = initial_cfg.save_to_file(&config_path);
    }

    let config_arc = Arc::new(Mutex::new(initial_cfg.clone()));
    let service_arc: Arc<Mutex<Option<Arc<ClipCaptureService>>>> = Arc::new(Mutex::new(None));
    let lifecycle = ServiceLifecycle::default();
    let library = Arc::new(Mutex::new(LibrarySelectionState::default()));
    let auto_started = Arc::new(AtomicBool::new(false));
    let auto_start_pending = Arc::new(AtomicBool::new(false));
    let gsi_updated_while_cs2_running = Arc::new(AtomicBool::new(false));
    let weapon_manual_empty = Arc::new(AtomicBool::new(false));
    let pending_restart_action: Arc<Mutex<Option<PendingRestartAction>>> =
        Arc::new(Mutex::new(None));
    let last_caps: Arc<Mutex<Option<FfmpegCapabilities>>> = Arc::new(Mutex::new(None));

    let feedback_timer = Rc::new(Timer::default());
    let output_dir_debounce = Rc::new(Timer::default());
    let ffmpeg_path_debounce = Rc::new(Timer::default());

    let lang = current_language(main_window);
    main_window
        .global::<ClipsState>()
        .set_is_grid_view(initial_is_grid_view);
    sync_config_to_ui(main_window, &initial_cfg, lang, false);
    refresh_library_into_ui(main_window, &initial_cfg, &library, lang);
    main_window
        .global::<ClipsState>()
        .set_runtime_status_label(i18n::clips_status_label(lang, 0).into());

    spawn_ffmpeg_probe(
        main_window.as_weak(),
        initial_cfg.ffmpeg_path.clone(),
        Arc::clone(&config_arc),
        config_path.clone(),
        Arc::clone(&service_arc),
        lifecycle.clone(),
        Arc::clone(&library),
        Arc::clone(&auto_started),
        Arc::clone(&auto_start_pending),
        Arc::clone(&last_caps),
        true,
    );

    let st = main_window.global::<ClipsState>();

    // Toggle ligar/desligar gravador (com alerta se GSI foi recém-instalado com CS2 aberto)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let auto_ref = Arc::clone(&auto_started);
        let pending_ref = Arc::clone(&auto_start_pending);
        let gsi_dirty = Arc::clone(&gsi_updated_while_cs2_running);
        let pending_action = Arc::clone(&pending_restart_action);
        let path = config_path.clone();
        st.on_toggle_recorder(move |enable| {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            let mut snapshot = cfg_ref.lock().map(|g| g.clone()).unwrap_or_default();

            if enable {
                let cs2_open = windows_api::is_cs2_process_running_win32().unwrap_or(false);
                let mut just_installed = false;
                if !is_gsi_cfg_installed_and_current(&snapshot, None)
                    && install_gsi_cfg(&snapshot, None).is_ok()
                {
                    just_installed = true;
                }
                if cs2_open && (just_installed || gsi_dirty.load(Ordering::SeqCst)) {
                    gsi_dirty.store(true, Ordering::SeqCst);
                    if let Ok(mut p) = pending_action.lock() {
                        *p = Some(PendingRestartAction::StartRecorder);
                    }
                    let st = ui.global::<ClipsState>();
                    st.set_restart_cs2_alert_message(
                        i18n::clips_restart_cs2_gsi_alert(lang).into(),
                    );
                    st.set_show_restart_cs2_alert(true);
                    return;
                }

                auto_ref.store(false, Ordering::SeqCst);
                pending_ref.store(false, Ordering::SeqCst);
                snapshot.enabled = true;
                if let Ok(mut g) = cfg_ref.lock() {
                    g.enabled = true;
                }
                let _ = snapshot.save_to_file(&path);
                start_service_async(
                    ui.as_weak(),
                    snapshot,
                    Arc::clone(&svc_ref),
                    Arc::clone(&cfg_ref),
                    lc_ref.clone(),
                    Arc::clone(&lib_ref),
                );
            } else {
                auto_ref.store(false, Ordering::SeqCst);
                pending_ref.store(false, Ordering::SeqCst);
                snapshot.enabled = false;
                if let Ok(mut g) = cfg_ref.lock() {
                    g.enabled = false;
                }
                let _ = snapshot.save_to_file(&path);
                stop_service_async(ui.as_weak(), Arc::clone(&svc_ref), lc_ref.clone());
            }
        });
    }

    // Toggle "Gravar clips automaticamente ao abrir o CS2" (sincronizado entre aba Configurar e ClipsView)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let auto_ref = Arc::clone(&auto_started);
        let pending_ref = Arc::clone(&auto_start_pending);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_auto_record_on_cs2_toggled(move |enable| {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.auto_record_on_cs2_launch = enable;
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            ui.global::<ClipsState>().set_auto_record_on_cs2_launch(enable);
            auto_save_config(
                &ui,
                &prev,
                &next,
                &path,
                &svc_ref,
                &cfg_ref,
                &lc_ref,
                &lib_ref,
                &timer,
                Some(i18n::clips_auto_record_toggled(lang, enable).to_string()),
            );
            if enable && windows_api::is_cs2_process_running_win32().unwrap_or(false) {
                let stabilize = if windows_api::is_cs2_window_ready_win32() {
                    Duration::from_secs(1)
                } else {
                    AUTO_START_POST_WINDOW_STABILIZE
                };
                schedule_auto_start_for_cs2(
                    ui.as_weak(),
                    Arc::clone(&cfg_ref),
                    Arc::clone(&svc_ref),
                    lc_ref.clone(),
                    Arc::clone(&lib_ref),
                    Arc::clone(&auto_ref),
                    Arc::clone(&pending_ref),
                    stabilize,
                );
            } else if !enable && pending_ref.swap(false, Ordering::SeqCst) {
                let _ = lc_ref.bump();
            }
        });
    }

    // Cancelar / Ativar assim mesmo no alerta de reinício do CS2
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let pending_action = Arc::clone(&pending_restart_action);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_cancel_restart_cs2_alert(move || {
            let Some(ui) = weak.upgrade() else { return };
            ui.global::<ClipsState>().set_show_restart_cs2_alert(false);
            let action = pending_action.lock().ok().and_then(|mut g| g.take());
            if let Some(PendingRestartAction::EnableOneTap { prev_headshot_only }) = action {
                if let Ok(mut cfg) = cfg_ref.lock() {
                    let prev = cfg.clone();
                    cfg.one_tap_only = false;
                    cfg.headshot_only = prev_headshot_only;
                    let next = cfg.clone();
                    drop(cfg);
                    let st = ui.global::<ClipsState>();
                    st.set_one_tap_only(false);
                    st.set_headshot_only(prev_headshot_only);
                    auto_save_config(
                        &ui,
                        &prev,
                        &next,
                        &path,
                        &svc_ref,
                        &cfg_ref,
                        &lc_ref,
                        &lib_ref,
                        &timer,
                        None,
                    );
                }
            }
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let auto_ref = Arc::clone(&auto_started);
        let pending_ref = Arc::clone(&auto_start_pending);
        let pending_action = Arc::clone(&pending_restart_action);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_activate_anyway_restart_cs2_alert(move || {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            ui.global::<ClipsState>().set_show_restart_cs2_alert(false);
            let action = pending_action.lock().ok().and_then(|mut g| g.take());
            match action {
                Some(PendingRestartAction::StartRecorder) | Some(PendingRestartAction::InstallGsi) => {
                    auto_ref.store(false, Ordering::SeqCst);
                    pending_ref.store(false, Ordering::SeqCst);
                    let mut snapshot = cfg_ref.lock().map(|g| g.clone()).unwrap_or_default();
                    snapshot.enabled = true;
                    if let Ok(mut g) = cfg_ref.lock() {
                        g.enabled = true;
                    }
                    let _ = snapshot.save_to_file(&path);
                    start_service_async(
                        ui.as_weak(),
                        snapshot,
                        Arc::clone(&svc_ref),
                        Arc::clone(&cfg_ref),
                        lc_ref.clone(),
                        Arc::clone(&lib_ref),
                    );
                }
                Some(PendingRestartAction::EnableOneTap { .. }) | None => {
                    show_feedback(
                        &ui,
                        &timer,
                        i18n::clips_onetap_activated_restart_note(lang).to_string(),
                        false,
                    );
                }
            }
        });
    }

    // Atualizar biblioteca
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let lib_ref = Arc::clone(&library);
        st.on_refresh_library(move || {
            if let Some(ui) = weak.upgrade() {
                if let Ok(cfg) = cfg_ref.lock() {
                    refresh_library_into_ui(&ui, &cfg, &lib_ref, current_language(&ui));
                }
            }
        });
    }

    // Editar pasta manualmente (auto-save com debounce de 600ms)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        let debounce = Rc::clone(&output_dir_debounce);
        st.on_output_dir_edited(move |val| {
            let trimmed = val.trim().to_string();
            if trimmed.is_empty() {
                return;
            }
            let weak_d = weak.clone();
            let cfg_d = Arc::clone(&cfg_ref);
            let svc_d = Arc::clone(&svc_ref);
            let lc_d = lc_ref.clone();
            let lib_d = Arc::clone(&lib_ref);
            let path_d = path.clone();
            let timer_d = Rc::clone(&timer);
            debounce.start(
                TimerMode::SingleShot,
                std::time::Duration::from_millis(600),
                move || {
                    let Some(ui) = weak_d.upgrade() else { return };
                    let (prev, next) = match cfg_d.lock() {
                        Ok(mut cfg) => {
                            let prev = cfg.clone();
                            cfg.output_clips_dir = PathBuf::from(&trimmed);
                            (prev, cfg.clone())
                        }
                        Err(_) => return,
                    };
                    if prev.output_clips_dir != next.output_clips_dir {
                        auto_save_config(
                            &ui,
                            &prev,
                            &next,
                            &path_d,
                            &svc_d,
                            &cfg_d,
                            &lc_d,
                            &lib_d,
                            &timer_d,
                            None,
                        );
                    }
                },
            );
        });
    }

    // Escolher pasta nativa do Windows (salva automaticamente)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        st.on_choose_output_folder(move || {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            let initial_dir = cfg_ref.lock().ok().map(|g| g.output_clips_dir.clone());
            let title = i18n::clips_folder_dialog_title(lang).to_string();
            let weak_bg = ui.as_weak();
            let cfg_bg = Arc::clone(&cfg_ref);
            let svc_bg = Arc::clone(&svc_ref);
            let lc_bg = lc_ref.clone();
            let lib_bg = Arc::clone(&lib_ref);
            let path_bg = path.clone();
            std::thread::spawn(move || {
                let picked = windows_api::pick_folder_dialog(initial_dir.as_deref(), &title);
                post_ui(&weak_bg, move |ui| {
                    let lang = current_language(ui);
                    match picked {
                        Ok(Some(folder)) => {
                            let pair = if let Ok(mut cfg) = cfg_bg.lock() {
                                let prev = cfg.clone();
                                cfg.output_clips_dir = folder.clone();
                                let _ = cfg.save_to_file(&path_bg);
                                Some((prev, cfg.clone()))
                            } else {
                                None
                            };
                            let st = ui.global::<ClipsState>();
                            st.set_output_dir_text(folder.to_string_lossy().into_owned().into());
                            st.set_feedback_is_error(false);
                            st.set_feedback_message(i18n::clips_folder_updated(lang).into());
                            if let Some((prev, next)) = pair {
                                if prev.output_clips_dir != next.output_clips_dir {
                                    if let Ok(mut lib) = lib_bg.lock() {
                                        lib.clear_selection();
                                    }
                                    st.set_pending_delete_file("".into());
                                    st.set_pending_delete_count(0);
                                }
                                refresh_library_into_ui(ui, &next, &lib_bg, lang);
                                let running = svc_bg
                                    .lock()
                                    .ok()
                                    .and_then(|g| g.as_ref().map(|s| s.is_running()))
                                    .unwrap_or(false);
                                if running && prev.requires_recorder_restart(&next) {
                                    start_service_async(
                                        ui.as_weak(),
                                        next,
                                        Arc::clone(&svc_bg),
                                        Arc::clone(&cfg_bg),
                                        lc_bg.clone(),
                                        Arc::clone(&lib_bg),
                                    );
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(err) => {
                            let st = ui.global::<ClipsState>();
                            st.set_feedback_is_error(true);
                            st.set_feedback_message(err.to_string().into());
                        }
                    }
                });
            });
        });
    }

    // Abrir pasta de saída no Explorer
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let timer = Rc::clone(&feedback_timer);
        st.on_open_output_folder(move || {
            let Some(ui) = weak.upgrade() else { return };
            let dir = cfg_ref
                .lock()
                .map(|g| g.output_clips_dir.clone())
                .unwrap_or_default();
            if let Err(err) = windows_api::open_folder(&dir) {
                show_feedback(&ui, &timer, err.to_string(), true);
            }
        });
    }

    // Reproduzir / Mostrar na pasta / Excluir clip
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let timer = Rc::clone(&feedback_timer);
        st.on_play_clip(move |file_name| {
            let Some(ui) = weak.upgrade() else { return };
            let target = cfg_ref
                .lock()
                .map(|g| g.output_clips_dir.join(file_name.as_str()))
                .unwrap_or_default();
            if let Err(err) = windows_api::shell_execute(&target.to_string_lossy(), None) {
                show_feedback(&ui, &timer, err.to_string(), true);
            }
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let timer = Rc::clone(&feedback_timer);
        st.on_reveal_clip(move |file_name| {
            let Some(ui) = weak.upgrade() else { return };
            let target = cfg_ref
                .lock()
                .map(|g| g.output_clips_dir.join(file_name.as_str()))
                .unwrap_or_default();
            if let Err(err) = windows_api::open_folder_and_select_file(&target) {
                show_feedback(&ui, &timer, err.to_string(), true);
            }
        });
    }
    {
        let weak = main_window.as_weak();
        let lib_ref = Arc::clone(&library);
        st.on_toggle_clip_selected(move |file_name| {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            if let Ok(mut lib) = lib_ref.lock() {
                lib.toggle(file_name.as_str());
                sync_library_models(&ui, &lib, lang);
            }
        });
    }
    {
        let weak = main_window.as_weak();
        let lib_ref = Arc::clone(&library);
        st.on_toggle_select_all_clips(move || {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            if let Ok(mut lib) = lib_ref.lock() {
                lib.toggle_all();
                sync_library_models(&ui, &lib, lang);
            }
        });
    }
    {
        let weak = main_window.as_weak();
        let lib_ref = Arc::clone(&library);
        st.on_clear_clip_selection(move || {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            ui.global::<ClipsState>().set_pending_delete_count(0);
            if let Ok(mut lib) = lib_ref.lock() {
                lib.clear_selection();
                sync_library_models(&ui, &lib, lang);
            }
        });
    }
    {
        let weak = main_window.as_weak();
        let lib_ref = Arc::clone(&library);
        st.on_request_delete_selected(move || {
            let Some(ui) = weak.upgrade() else { return };
            let count = lib_ref.lock().map(|lib| lib.selected.len()).unwrap_or(0);
            if count > 0 {
                let st = ui.global::<ClipsState>();
                st.set_pending_delete_file("".into());
                st.set_pending_delete_count(count as i32);
            }
        });
    }
    {
        let weak = main_window.as_weak();
        st.on_request_delete_clip(move |file_name| {
            if let Some(ui) = weak.upgrade() {
                let st = ui.global::<ClipsState>();
                st.set_pending_delete_count(0);
                st.set_pending_delete_file(file_name);
            }
        });
    }
    {
        let weak = main_window.as_weak();
        st.on_cancel_delete_clip(move || {
            if let Some(ui) = weak.upgrade() {
                let st = ui.global::<ClipsState>();
                st.set_pending_delete_file("".into());
                st.set_pending_delete_count(0);
            }
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let lib_ref = Arc::clone(&library);
        let timer = Rc::clone(&feedback_timer);
        st.on_confirm_delete_clip(move |file_name| {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            let st = ui.global::<ClipsState>();
            st.set_pending_delete_file("".into());
            st.set_pending_delete_count(0);
            let dir = cfg_ref
                .lock()
                .map(|g| g.output_clips_dir.clone())
                .unwrap_or_default();
            match delete_saved_clip(&dir, file_name.as_str()) {
                Ok(()) => {
                    if let Ok(mut lib) = lib_ref.lock() {
                        lib.selected.remove(file_name.as_str());
                    }
                    if let Ok(cfg) = cfg_ref.lock() {
                        refresh_library_into_ui(&ui, &cfg, &lib_ref, lang);
                    }
                    show_feedback(&ui, &timer, i18n::clips_deleted_ok(lang).to_string(), false);
                }
                Err(err) => {
                    show_feedback(&ui, &timer, err.to_string(), true);
                }
            }
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let lib_ref = Arc::clone(&library);
        let timer = Rc::clone(&feedback_timer);
        st.on_confirm_delete_selected(move || {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            let st = ui.global::<ClipsState>();
            st.set_pending_delete_file("".into());
            st.set_pending_delete_count(0);
            let targets = lib_ref
                .lock()
                .map(|lib| lib.selected_sorted())
                .unwrap_or_default();
            if targets.is_empty() {
                return;
            }
            let dir = cfg_ref
                .lock()
                .map(|g| g.output_clips_dir.clone())
                .unwrap_or_default();
            let mut deleted = 0usize;
            let mut failed = 0usize;
            let mut deleted_names = Vec::new();
            for name in targets {
                match delete_saved_clip(&dir, &name) {
                    Ok(()) => {
                        deleted += 1;
                        deleted_names.push(name);
                    }
                    Err(_) => {
                        failed += 1;
                    }
                }
            }
            if let Ok(mut lib) = lib_ref.lock() {
                for name in deleted_names {
                    lib.selected.remove(&name);
                }
            }
            if let Ok(cfg) = cfg_ref.lock() {
                refresh_library_into_ui(&ui, &cfg, &lib_ref, lang);
            }
            show_feedback(
                &ui,
                &timer,
                i18n::clips_deleted_many_result(lang, deleted, failed),
                failed > 0 && deleted == 0,
            );
        });
    }

    // Mínimo de kills (auto-save)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_min_kills_selected(move |k| {
            let Some(ui) = weak.upgrade() else { return };
            let clamped = k.clamp(1, 5) as u32;
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.min_kills_per_clip = clamped;
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            ui.global::<ClipsState>().set_min_kills(clamped as i32);
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }

    // Somente Headshot (auto-save)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_headshot_only_toggled(move |val| {
            let Some(ui) = weak.upgrade() else { return };
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.headshot_only = val;
                    if !val && cfg.one_tap_only {
                        cfg.one_tap_only = false;
                    }
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            let st = ui.global::<ClipsState>();
            st.set_headshot_only(val);
            if !val {
                st.set_one_tap_only(false);
            }
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }

    // Somente One Tap (substitui .cfg automaticamente + avisa reinício se CS2 estiver aberto + auto-save)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let gsi_dirty = Arc::clone(&gsi_updated_while_cs2_running);
        let pending_action = Arc::clone(&pending_restart_action);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_one_tap_only_toggled(move |val| {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.one_tap_only = val;
                    if val {
                        cfg.headshot_only = true;
                    }
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };

            let st = ui.global::<ClipsState>();
            st.set_one_tap_only(val);
            if val {
                st.set_headshot_only(true);
            }

            if val {
                match install_gsi_cfg(&next, None) {
                    Ok(_) => {
                        let cs2_open = windows_api::is_cs2_process_running_win32().unwrap_or(false);
                        if cs2_open {
                            gsi_dirty.store(true, Ordering::SeqCst);
                            if let Ok(mut p) = pending_action.lock() {
                                *p = Some(PendingRestartAction::EnableOneTap {
                                    prev_headshot_only: prev.headshot_only,
                                });
                            }
                            st.set_restart_cs2_alert_message(
                                i18n::clips_onetap_cfg_replaced_restart_alert(lang).into(),
                            );
                            st.set_show_restart_cs2_alert(true);
                        }
                        auto_save_config(
                            &ui,
                            &prev,
                            &next,
                            &path,
                            &svc_ref,
                            &cfg_ref,
                            &lc_ref,
                            &lib_ref,
                            &timer,
                            Some(i18n::clips_onetap_cfg_replaced_saved(lang).to_string()),
                        );
                    }
                    Err(err) => {
                        auto_save_config(
                            &ui,
                            &prev,
                            &next,
                            &path,
                            &svc_ref,
                            &cfg_ref,
                            &lc_ref,
                            &lib_ref,
                            &timer,
                            Some(i18n::clips_onetap_cfg_replace_failed(lang, &err)),
                        );
                    }
                }
            } else {
                auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
            }
        });
    }

    // Todas as armas -> ativa TODAS na cor verde + auto-save
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let manual_empty = Arc::clone(&weapon_manual_empty);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_toggle_all_weapons(move || {
            let Some(ui) = weak.upgrade() else { return };
            manual_empty.store(false, Ordering::SeqCst);
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.allowed_weapons.clear();
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            sync_weapon_groups(&ui, &next, false, current_language(&ui));
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }

    // Desmarcar todas (para escolha manual rápida de poucas armas)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let manual_empty = Arc::clone(&weapon_manual_empty);
        st.on_clear_all_weapons(move || {
            let Some(ui) = weak.upgrade() else { return };
            manual_empty.store(true, Ordering::SeqCst);
            if let Ok(cfg) = cfg_ref.lock() {
                sync_weapon_groups(&ui, &cfg, true, current_language(&ui));
            }
        });
    }

    // Alternar arma específica (auto-save)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let manual_empty = Arc::clone(&weapon_manual_empty);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_toggle_weapon(move |id| {
            let Some(ui) = weak.upgrade() else { return };
            let normalized = normalize_weapon_id(id.as_str());
            let was_manual_empty = manual_empty.swap(false, Ordering::SeqCst);
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    if was_manual_empty {
                        cfg.allowed_weapons = vec![normalized];
                    } else if cfg.allowed_weapons.is_empty() {
                        // Todas estavam ativas: desmarca apenas a clicada mantendo as outras 23 verdes
                        cfg.allowed_weapons = all_known_weapon_ids()
                            .into_iter()
                            .filter(|w| *w != normalized)
                            .collect();
                    } else if let Some(pos) = cfg
                        .allowed_weapons
                        .iter()
                        .position(|w| normalize_weapon_id(w) == normalized)
                    {
                        cfg.allowed_weapons.remove(pos);
                    } else {
                        cfg.allowed_weapons.push(normalized);
                    }
                    normalize_allowed_weapons_in_place(&mut cfg.allowed_weapons);
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            sync_weapon_groups(&ui, &next, false, current_language(&ui));
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }

    // Tempos antes/pós-kill e janela multi-kill (auto-save)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_pre_kill_changed(move |val| {
            let Some(ui) = weak.upgrade() else { return };
            let clamped = val.clamp(3, 120) as u64;
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.pre_kill_secs = clamped;
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            ui.global::<ClipsState>().set_pre_kill_secs(clamped as i32);
            sync_window_summary(&ui, &next, current_language(&ui));
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_post_kill_changed(move |val| {
            let Some(ui) = weak.upgrade() else { return };
            let clamped = val.clamp(1, 30) as u64;
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.post_kill_delay_secs = clamped;
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            ui.global::<ClipsState>().set_post_kill_secs(clamped as i32);
            sync_window_summary(&ui, &next, current_language(&ui));
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_multi_kill_window_changed(move |val| {
            let Some(ui) = weak.upgrade() else { return };
            let clamped = val.clamp(0, 60) as u64;
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.multi_kill_window_secs = clamped;
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            ui.global::<ClipsState>()
                .set_multi_kill_window_secs(clamped as i32);
            sync_window_summary(&ui, &next, current_language(&ui));
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }

    // Encoder AUTO / manual, resolução, FPS, bitrate e FFmpeg (auto-save)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let caps_ref = Arc::clone(&last_caps);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_encoder_auto_clicked(move || {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            let cached_caps = caps_ref.lock().ok().and_then(|g| g.clone());
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.encoder_auto = true;
                    if let Some(caps) = cached_caps.as_ref() {
                        if let Some(best) = caps.recommended_encoder {
                            cfg.encoder = best;
                        }
                    }
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            let st = ui.global::<ClipsState>();
            st.set_encoder_auto(true);
            st.set_encoder_index(encoder_to_index(next.encoder));
            if let Some(caps) = cached_caps.as_ref() {
                sync_encoder_and_capture_hints(&ui, &next, caps, lang);
            }
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let caps_ref = Arc::clone(&last_caps);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_encoder_selected(move |idx| {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.encoder_auto = false;
                    cfg.encoder = index_to_encoder(idx);
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            let st = ui.global::<ClipsState>();
            st.set_encoder_auto(false);
            st.set_encoder_index(idx);
            if let Ok(caps_guard) = caps_ref.lock() {
                if let Some(caps) = caps_guard.as_ref() {
                    sync_encoder_and_capture_hints(&ui, &next, caps, lang);
                }
            }
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_resolution_selected(move |idx| {
            let Some(ui) = weak.upgrade() else { return };
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    let (w, h) = index_to_resolution(idx);
                    cfg.width = w;
                    cfg.height = h;
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            ui.global::<ClipsState>().set_resolution_index(idx);
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_fps_selected(move |fps| {
            let Some(ui) = weak.upgrade() else { return };
            let clamped = fps.clamp(15, 240) as u32;
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.fps = clamped;
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            ui.global::<ClipsState>().set_fps_value(clamped as i32);
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        st.on_bitrate_selected(move |kbps| {
            let Some(ui) = weak.upgrade() else { return };
            let clamped = kbps.max(500) as u32;
            let (prev, next) = match cfg_ref.lock() {
                Ok(mut cfg) => {
                    let prev = cfg.clone();
                    cfg.bitrate_kbps = clamped;
                    (prev, cfg.clone())
                }
                Err(_) => return,
            };
            ui.global::<ClipsState>().set_bitrate_kbps(clamped as i32);
            auto_save_config(&ui, &prev, &next, &path, &svc_ref, &cfg_ref, &lc_ref, &lib_ref, &timer, None);
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let path = config_path.clone();
        let timer = Rc::clone(&feedback_timer);
        let debounce = Rc::clone(&ffmpeg_path_debounce);
        st.on_ffmpeg_path_edited(move |val| {
            let trimmed = val.trim().to_string();
            if trimmed.is_empty() {
                return;
            }
            let weak_d = weak.clone();
            let cfg_d = Arc::clone(&cfg_ref);
            let svc_d = Arc::clone(&svc_ref);
            let lc_d = lc_ref.clone();
            let lib_d = Arc::clone(&lib_ref);
            let path_d = path.clone();
            let timer_d = Rc::clone(&timer);
            debounce.start(
                TimerMode::SingleShot,
                std::time::Duration::from_millis(600),
                move || {
                    let Some(ui) = weak_d.upgrade() else { return };
                    let (prev, next) = match cfg_d.lock() {
                        Ok(mut cfg) => {
                            let prev = cfg.clone();
                            cfg.ffmpeg_path = trimmed.clone();
                            (prev, cfg.clone())
                        }
                        Err(_) => return,
                    };
                    if prev.ffmpeg_path != next.ffmpeg_path {
                        auto_save_config(
                            &ui,
                            &prev,
                            &next,
                            &path_d,
                            &svc_d,
                            &cfg_d,
                            &lc_d,
                            &lib_d,
                            &timer_d,
                            None,
                        );
                    }
                },
            );
        });
    }
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let svc_ref = Arc::clone(&service_arc);
        let lc_ref = lifecycle.clone();
        let lib_ref = Arc::clone(&library);
        let auto_ref = Arc::clone(&auto_started);
        let pending_ref = Arc::clone(&auto_start_pending);
        let caps_ref = Arc::clone(&last_caps);
        let path = config_path.clone();
        st.on_check_ffmpeg_clicked(move || {
            let ff = cfg_ref
                .lock()
                .map(|g| g.ffmpeg_path.clone())
                .unwrap_or_else(|_| "ffmpeg".to_string());
            spawn_ffmpeg_probe(
                weak.clone(),
                ff,
                Arc::clone(&cfg_ref),
                path.clone(),
                Arc::clone(&svc_ref),
                lc_ref.clone(),
                Arc::clone(&lib_ref),
                Arc::clone(&auto_ref),
                Arc::clone(&pending_ref),
                Arc::clone(&caps_ref),
                false,
            );
        });
    }

    // Instalar GSI no CS2 (com alerta de reinício se CS2 estiver em execução)
    {
        let weak = main_window.as_weak();
        let cfg_ref = Arc::clone(&config_arc);
        let gsi_dirty = Arc::clone(&gsi_updated_while_cs2_running);
        let pending_action = Arc::clone(&pending_restart_action);
        let timer = Rc::clone(&feedback_timer);
        st.on_install_gsi_clicked(move || {
            let Some(ui) = weak.upgrade() else { return };
            let lang = current_language(&ui);
            let snapshot = cfg_ref.lock().map(|g| g.clone()).unwrap_or_default();
            match install_gsi_cfg(&snapshot, None) {
                Ok(target) => {
                    if windows_api::is_cs2_process_running_win32().unwrap_or(false) {
                        gsi_dirty.store(true, Ordering::SeqCst);
                        if let Ok(mut p) = pending_action.lock() {
                            *p = Some(PendingRestartAction::InstallGsi);
                        }
                        let st = ui.global::<ClipsState>();
                        st.set_restart_cs2_alert_message(
                            i18n::clips_restart_cs2_gsi_alert(lang).into(),
                        );
                        st.set_show_restart_cs2_alert(true);
                    }
                    show_feedback(
                        &ui,
                        &timer,
                        i18n::clips_gsi_installed(lang, &target.to_string_lossy()),
                        false,
                    );
                }
                Err(err) => {
                    show_feedback(&ui, &timer, err.to_string(), true);
                }
            }
        });
    }

    ClipsController {
        config: config_arc,
        service: service_arc,
        lifecycle,
        auto_started,
        auto_start_pending,
        gsi_updated_while_cs2_running,
        weapon_manual_empty,
        last_caps,
        library,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item(name: &str) -> ClipLibraryItem {
        ClipLibraryItem {
            path: PathBuf::from(name),
            file_name: name.to_string(),
            size_bytes: 1024,
            modified_secs: 100,
            map_name: "de_mirage".to_string(),
            reason_label: "1-TAP".to_string(),
            weapon_label: "AK-47".to_string(),
            created_display: "23/12/2026 10:00".to_string(),
        }
    }

    fn sample_row(name: &str, selected: bool) -> ClipItemRow {
        ClipItemRow {
            file_name: name.into(),
            title: "de_mirage — 1-TAP".into(),
            map_label: "de_mirage".into(),
            reason_label: "1-TAP".into(),
            weapon_label: "AK-47".into(),
            created_display: "23/12/2026 10:00".into(),
            size_display: "1 KB".into(),
            selected,
        }
    }

    #[test]
    fn test_build_clip_grid_rows_chunks_by_three_with_empty_slots() {
        let rows = vec![
            sample_row("a.mp4", true),
            sample_row("b.mp4", false),
            sample_row("c.mp4", false),
            sample_row("d.mp4", true),
        ];
        let grid = build_clip_grid_rows(&rows);
        assert_eq!(grid.len(), 2);

        assert!(grid[0].cell_0.present);
        assert_eq!(grid[0].cell_0.item.file_name, "a.mp4");
        assert!(grid[0].cell_0.item.selected);
        assert!(grid[0].cell_1.present);
        assert!(grid[0].cell_2.present);

        assert!(grid[1].cell_0.present);
        assert_eq!(grid[1].cell_0.item.file_name, "d.mp4");
        assert!(!grid[1].cell_1.present);
        assert!(!grid[1].cell_2.present);
    }

    #[test]
    fn test_library_selection_state_toggle_select_all_clear_and_prune() {
        let mut state = LibrarySelectionState::default();
        state.replace_items(
            vec![sample_item("a.mp4"), sample_item("b.mp4"), sample_item("c.mp4")],
            3072,
        );
        state.toggle("b.mp4");
        state.toggle("missing.mp4");
        assert_eq!(state.selected_sorted(), vec!["b.mp4".to_string()]);

        state.toggle_all();
        assert_eq!(
            state.selected_sorted(),
            vec!["a.mp4".to_string(), "b.mp4".to_string(), "c.mp4".to_string()]
        );

        state.replace_items(vec![sample_item("a.mp4"), sample_item("c.mp4")], 2048);
        assert_eq!(
            state.selected_sorted(),
            vec!["a.mp4".to_string(), "c.mp4".to_string()]
        );

        state.toggle_all();
        assert!(state.selected_sorted().is_empty());

        state.toggle("a.mp4");
        state.clear_selection();
        assert!(state.selected_sorted().is_empty());
    }

    #[test]
    fn test_encoder_and_resolution_mapping_roundtrip() {
        for idx in 0..=2 {
            assert_eq!(encoder_to_index(index_to_encoder(idx)), idx);
        }
        for idx in 0..=3 {
            let (w, h) = index_to_resolution(idx);
            assert_eq!(resolution_to_index(w, h), idx);
        }
    }

    #[test]
    fn test_weapon_groups_cover_all_cs2_weapons_without_duplicates() {
        let mut all_ids = Vec::new();
        for group in [RIFLE_IDS, TACTICAL_IDS, PISTOL_IDS, EXTRA_IDS] {
            for id in group {
                assert!(!all_ids.contains(id), "Arma duplicada nos grupos: {id}");
                assert!(
                    CS2_WEAPONS.iter().any(|w| w.id == *id),
                    "Arma ausente em CS2_WEAPONS: {id}"
                );
                all_ids.push(*id);
            }
        }
        assert_eq!(all_ids.len(), CS2_WEAPONS.len());
    }

    #[test]
    fn test_normalize_allowed_weapons_collapses_full_set_to_empty() {
        let mut full = all_known_weapon_ids();
        normalize_allowed_weapons_in_place(&mut full);
        assert!(full.is_empty());

        let mut subset = vec!["weapon_ak47".to_string(), "ak47".to_string()];
        normalize_allowed_weapons_in_place(&mut subset);
        assert_eq!(subset, vec!["weapon_ak47".to_string()]);
    }
}
