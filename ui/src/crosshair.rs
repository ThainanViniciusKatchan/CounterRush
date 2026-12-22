use std::cell::RefCell;
use std::rc::Rc;

use counterrush_core::{
    format_crosshair_cfg, list_cfg_files_in_dir, render_crosshair_preview,
    save_crosshair_to_cfg_with_local_fallback, windows_api, BindDirectories, Crosshair,
    CrosshairStyle, OutlineMode, PreviewBackground, PreviewMode, PreviewOptions,
};
use slint::{
    Color, ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};

use crate::{CrosshairState, MainWindow};

const MAX_UNDO_HISTORY: usize = 64;
const PREVIEW_WIDTH: u32 = 832;
const PREVIEW_HEIGHT: u32 = 184;

struct ControllerState {
    current: Crosshair,
    undo_stack: Vec<Crosshair>,
    dirs: BindDirectories,
    is_syncing: bool,
    is_dragging_slider: bool,
    drag_undo_recorded: bool,
}

impl ControllerState {
    fn new(dirs: BindDirectories) -> Self {
        Self {
            current: Crosshair::default(),
            undo_stack: Vec::new(),
            dirs,
            is_syncing: false,
            is_dragging_slider: false,
            drag_undo_recorded: false,
        }
    }

    fn push_undo(&mut self, previous: Crosshair) {
        if self.undo_stack.last() == Some(&previous) {
            return;
        }
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(previous);
    }
}

fn trim_short(value: f32) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let normalized = if rounded == -0.0 { 0.0 } else { rounded };
    let text = format!("{normalized:.2}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn build_preview_image(crosshair: &Crosshair, state: &CrosshairState) -> Image {
    let bg = PreviewBackground::from_u8(state.get_preview_bg().max(0) as u8);
    let mode = PreviewMode::from_u8(state.get_preview_mode().max(0) as u8);
    let zoom = state.get_preview_zoom().clamp(1, 4) as f32;
    let options = PreviewOptions {
        width: PREVIEW_WIDTH,
        height: PREVIEW_HEIGHT,
        zoom,
        background: bg,
        mode,
        show_target: state.get_show_target(),
        simulated_spread: state.get_simulated_spread().clamp(0.0, 1.0),
    };
    let rendered = render_crosshair_preview(crosshair, &options);
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &rendered.rgba,
        rendered.width,
        rendered.height,
    );
    Image::from_rgba8(buf)
}

fn refresh_preview_only(crosshair: &Crosshair, state: &CrosshairState) {
    let bg = PreviewBackground::from_u8(state.get_preview_bg().max(0) as u8);
    state.set_preview_bg_label(bg.label().into());
    state.set_preview_image(build_preview_image(crosshair, state));
}

fn push_model_to_ui(ctrl: &mut ControllerState, ui: &MainWindow) {
    ctrl.is_syncing = true;
    let x = &ctrl.current;
    let st = ui.global::<CrosshairState>();

    st.set_style(x.style.as_u8() as i32);
    st.set_is_dynamic_style(x.style.is_dynamic());
    st.set_length(x.length);
    st.set_gap(x.gap);
    st.set_thickness(x.thickness);
    st.set_screen_height(x.screen_height);
    st.set_color_r(x.color_r as i32);
    st.set_color_g(x.color_g as i32);
    st.set_color_b(x.color_b as i32);
    st.set_color_a(x.color_a as i32);
    st.set_preview_main_color(Color::from_argb_u8(x.color_a, x.color_r, x.color_g, x.color_b));
    st.set_outline(x.outline.as_u8() as i32);
    st.set_outline_r(x.outline_r as i32);
    st.set_outline_g(x.outline_g as i32);
    st.set_outline_b(x.outline_b as i32);
    st.set_outline_a(x.outline_a as i32);
    st.set_preview_outline_color(Color::from_argb_u8(
        x.outline_a,
        x.outline_r,
        x.outline_g,
        x.outline_b,
    ));
    st.set_outlinethickness(x.outlinethickness);
    st.set_dot(x.dot);
    st.set_t_style(x.t_style);
    st.set_follow_recoil(x.follow_recoil);
    st.set_dynamic_spread_limit(x.dynamic_spread_limit);
    st.set_dynamic_splitdist(x.dynamic_splitdist);
    st.set_dynamic_splitalpha_innermod(x.dynamic_splitalpha_innermod);
    st.set_dynamic_splitalpha_outermod(x.dynamic_splitalpha_outermod);
    st.set_dynamic_maxdist_splitratio(x.dynamic_maxdist_splitratio);
    st.set_sniper_width(x.sniper_width);
    st.set_sniper_show_normal_inaccuracy(x.sniper_show_normal_inaccuracy);
    st.set_friendly_warning(x.friendly_warning);
    st.set_ironsight_dot_scale(x.ironsight_dot_scale);
    st.set_ironsight_use_crosshair_color(x.ironsight_use_crosshair_color);
    st.set_show_observer_crosshair(x.show_observer_crosshair);
    st.set_observed_bot_crosshair(x.observed_bot_crosshair);
    if st.get_share_code().as_str() != x.share_code.as_str() {
        st.set_share_code(x.share_code.clone().into());
    }

    st.set_can_undo(!ctrl.undo_stack.is_empty());
    st.set_telemetry_summary(
        format!(
            "{}p · L {} · T {} · G {}",
            x.screen_height.round() as i32,
            trim_short(x.length),
            trim_short(x.thickness),
            trim_short(x.gap)
        )
        .into(),
    );
    st.set_generated_cfg_text(format_crosshair_cfg(x).into());
    refresh_preview_only(x, &st);
    ctrl.is_syncing = false;
}

fn read_model_from_ui(state: &CrosshairState) -> Crosshair {
    let mut c = Crosshair {
        style: CrosshairStyle::from_u8(state.get_style().clamp(0, 255) as u8),
        length: state.get_length(),
        gap: state.get_gap(),
        thickness: state.get_thickness(),
        screen_height: state.get_screen_height(),
        color_r: state.get_color_r().clamp(0, 255) as u8,
        color_g: state.get_color_g().clamp(0, 255) as u8,
        color_b: state.get_color_b().clamp(0, 255) as u8,
        color_a: state.get_color_a().clamp(0, 255) as u8,
        outline: OutlineMode::from_u8(state.get_outline().clamp(0, 255) as u8),
        outline_r: state.get_outline_r().clamp(0, 255) as u8,
        outline_g: state.get_outline_g().clamp(0, 255) as u8,
        outline_b: state.get_outline_b().clamp(0, 255) as u8,
        outline_a: state.get_outline_a().clamp(0, 255) as u8,
        outlinethickness: state.get_outlinethickness(),
        dot: state.get_dot(),
        t_style: state.get_t_style(),
        follow_recoil: state.get_follow_recoil(),
        dynamic_spread_limit: state.get_dynamic_spread_limit(),
        dynamic_splitdist: state.get_dynamic_splitdist(),
        dynamic_splitalpha_innermod: state.get_dynamic_splitalpha_innermod(),
        dynamic_splitalpha_outermod: state.get_dynamic_splitalpha_outermod(),
        dynamic_maxdist_splitratio: state.get_dynamic_maxdist_splitratio(),
        sniper_width: state.get_sniper_width(),
        sniper_show_normal_inaccuracy: state.get_sniper_show_normal_inaccuracy(),
        friendly_warning: state.get_friendly_warning(),
        ironsight_dot_scale: state.get_ironsight_dot_scale(),
        ironsight_use_crosshair_color: state.get_ironsight_use_crosshair_color(),
        show_observer_crosshair: state.get_show_observer_crosshair(),
        observed_bot_crosshair: state.get_observed_bot_crosshair(),
        share_code: state.get_share_code().to_string(),
    };
    c.clamp_fields();
    c
}

fn populate_existing_cfg_list(dirs: &BindDirectories, state: &CrosshairState) {
    let files: Vec<SharedString> = list_cfg_files_in_dir(&dirs.local_cfg_dir)
        .into_iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(SharedString::from))
        .collect();
    state.set_existing_cfg_files(ModelRc::new(VecModel::from(files)));
}

fn set_status(state: &CrosshairState, kind: &str, message: impl Into<SharedString>) {
    state.set_status_kind(kind.into());
    state.set_status_message(message.into());
}

pub fn refresh_existing_cfg_files(ui: &MainWindow, dirs: &BindDirectories) {
    let st = ui.global::<CrosshairState>();
    populate_existing_cfg_list(dirs, &st);
}

pub fn wire_crosshair_view(ui: &MainWindow, dirs: BindDirectories) {
    let ctrl = Rc::new(RefCell::new(ControllerState::new(dirs)));
    {
        let mut guard = ctrl.borrow_mut();
        let st = ui.global::<CrosshairState>();
        populate_existing_cfg_list(&guard.dirs, &st);
        push_model_to_ui(&mut guard, ui);
        set_status(
            &st,
            "info",
            "Ajuste os parâmetros para visualizar a mira em tempo real.",
        );
    }

    let weak = ui.as_weak();
    let st = ui.global::<CrosshairState>();

    {
        let ctrl = ctrl.clone();
        st.on_slider_drag_started(move || {
            let mut guard = ctrl.borrow_mut();
            guard.is_dragging_slider = true;
            guard.drag_undo_recorded = false;
        });
    }

    {
        let ctrl = ctrl.clone();
        st.on_slider_drag_ended(move || {
            let mut guard = ctrl.borrow_mut();
            guard.is_dragging_slider = false;
            guard.drag_undo_recorded = false;
        });
    }

    {
        let ctrl = ctrl.clone();
        let weak = weak.clone();
        st.on_param_changed(move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut guard = ctrl.borrow_mut();
            if guard.is_syncing {
                return;
            }
            let st = ui.global::<CrosshairState>();
            let next = read_model_from_ui(&st);
            if next != guard.current {
                let prev = guard.current.clone();
                if !guard.is_dragging_slider || !guard.drag_undo_recorded {
                    guard.push_undo(prev);
                    if guard.is_dragging_slider {
                        guard.drag_undo_recorded = true;
                    }
                }
                guard.current = next;
                push_model_to_ui(&mut guard, &ui);
            }
        });
    }

    {
        let ctrl = ctrl.clone();
        let weak = weak.clone();
        st.on_preview_settings_changed(move || {
            let Some(ui) = weak.upgrade() else { return };
            let guard = ctrl.borrow();
            let st = ui.global::<CrosshairState>();
            refresh_preview_only(&guard.current, &st);
        });
    }

    {
        let ctrl = ctrl.clone();
        let weak = weak.clone();
        st.on_apply_color_swatch(move |r, g, b| {
            let Some(ui) = weak.upgrade() else { return };
            let mut guard = ctrl.borrow_mut();
            let prev = guard.current.clone();
            guard.current.color_r = r.clamp(0, 255) as u8;
            guard.current.color_g = g.clamp(0, 255) as u8;
            guard.current.color_b = b.clamp(0, 255) as u8;
            if guard.current != prev {
                guard.push_undo(prev);
                push_model_to_ui(&mut guard, &ui);
            }
        });
    }

    {
        let ctrl = ctrl.clone();
        let weak = weak.clone();
        st.on_apply_screen_height(move |h| {
            let Some(ui) = weak.upgrade() else { return };
            let mut guard = ctrl.borrow_mut();
            let prev = guard.current.clone();
            guard.current.screen_height = h;
            guard.current.clamp_fields();
            if guard.current != prev {
                guard.push_undo(prev);
                push_model_to_ui(&mut guard, &ui);
            }
        });
    }

    {
        let ctrl = ctrl.clone();
        let weak = weak.clone();
        st.on_undo_clicked(move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut guard = ctrl.borrow_mut();
            if let Some(prev) = guard.undo_stack.pop() {
                guard.current = prev;
                push_model_to_ui(&mut guard, &ui);
                let st = ui.global::<CrosshairState>();
                set_status(&st, "info", "Última alteração desfeita.");
            }
        });
    }

    {
        let ctrl = ctrl.clone();
        let weak = weak.clone();
        st.on_reset_clicked(move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut guard = ctrl.borrow_mut();
            let default_crosshair = Crosshair::default();
            if guard.current != default_crosshair {
                let prev = guard.current.clone();
                guard.push_undo(prev);
                guard.current = default_crosshair;
            }
            push_model_to_ui(&mut guard, &ui);
            let st = ui.global::<CrosshairState>();
            set_status(&st, "warning", "Parâmetros da mira restaurados para o padrão CS2.");
        });
    }

    {
        let ctrl = ctrl.clone();
        let weak = weak.clone();
        st.on_randomize_clicked(move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut guard = ctrl.borrow_mut();
            let prev = guard.current.clone();
            let screen_height = prev.screen_height;
            let mut randomized = Crosshair::random(screen_height);
            if randomized == prev {
                randomized = Crosshair::random(screen_height);
            }
            guard.push_undo(prev);
            guard.current = randomized;
            push_model_to_ui(&mut guard, &ui);
            let st = ui.global::<CrosshairState>();
            set_status(
                &st,
                "success",
                "Mira aleatória gerada! Use Desfazer para voltar à anterior.",
            );
        });
    }

    {
        let ctrl = ctrl.clone();
        let weak = weak.clone();
        st.on_copy_cfg_clicked(move || {
            let Some(ui) = weak.upgrade() else { return };
            let guard = ctrl.borrow();
            let st = ui.global::<CrosshairState>();
            let cfg_text = format_crosshair_cfg(&guard.current);
            match windows_api::set_clipboard_text(&cfg_text) {
                Ok(()) => set_status(
                    &st,
                    "success",
                    "Comandos .cfg da mira copiados para a área de transferência.",
                ),
                Err(err) => set_status(
                    &st,
                    "error",
                    format!("Falha ao copiar para o clipboard: {err}"),
                ),
            }
        });
    }

    {
        let ctrl = ctrl.clone();
        let weak = weak.clone();
        st.on_refresh_cfg_files(move || {
            let Some(ui) = weak.upgrade() else { return };
            let guard = ctrl.borrow();
            let st = ui.global::<CrosshairState>();
            populate_existing_cfg_list(&guard.dirs, &st);
        });
    }

    {
        let weak = weak.clone();
        st.on_existing_cfg_selected(move |file_name| {
            let Some(ui) = weak.upgrade() else { return };
            let st = ui.global::<CrosshairState>();
            set_status(
                &st,
                "info",
                format!("Arquivo selecionado: {file_name}. Clique em SALVAR .CFG para gravar a mira."),
            );
        });
    }

    {
        let ctrl = ctrl.clone();
        let weak = weak.clone();
        st.on_save_cfg_clicked(move || {
            let Some(ui) = weak.upgrade() else { return };
            let guard = ctrl.borrow();
            let st = ui.global::<CrosshairState>();
            let file_name = st.get_cfg_file_name().to_string();
            match save_crosshair_to_cfg_with_local_fallback(&guard.dirs, &file_name, &guard.current)
            {
                Ok(report) => {
                    st.set_cfg_file_name(report.file_name.clone().into());
                    populate_existing_cfg_list(&guard.dirs, &st);
                    if let Some(warn) = report.cs2_sync_warning {
                        set_status(&st, "warning", warn);
                    } else if report.created_new {
                        set_status(
                            &st,
                            "success",
                            format!(
                                "Arquivo '{}' criado com a mira em config\\cfg e no CS2.",
                                report.file_name
                            ),
                        );
                    } else {
                        set_status(
                            &st,
                            "success",
                            format!(
                                "Mira atualizada em '{}' (backup salvo em config\\cfg\\bkp).",
                                report.file_name
                            ),
                        );
                    }
                }
                Err(err) => {
                    set_status(&st, "error", format!("Erro ao salvar .cfg: {err}"));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppTray;
    use slint::Model;

    #[test]
    fn test_crosshair_view_integrated_wiring_and_navigation() {
        let temp = tempfile::tempdir().expect("Falha ao criar tempdir");
        let local_cfg = temp.path().join("local_cfg");
        let bkp_cfg = local_cfg.join("bkp");
        let cs2_cfg = temp.path().join("cs2_cfg");
        std::fs::create_dir_all(&local_cfg).unwrap();
        std::fs::create_dir_all(&cs2_cfg).unwrap();
        std::fs::write(local_cfg.join("autoexec.cfg"), "// autoexec\n").unwrap();

        let dirs = BindDirectories::with_paths(&local_cfg, &bkp_cfg, &cs2_cfg);
        let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
        let app_tray = AppTray::new().expect("Falha ao instanciar AppTray");
        let settings_path = temp.path().join("settings.json");

        assert!(
            !ui.get_show_crosshair_view(),
            "Painel deve iniciar sem Criador de Mira aberto"
        );

        crate::tray::setup_tray(&ui, &app_tray, settings_path, false, || {});
        wire_crosshair_view(&ui, dirs.clone());

        let st = ui.global::<CrosshairState>();
        let preview_size = st.get_preview_image().size();
        assert_eq!((preview_size.width, preview_size.height), (PREVIEW_WIDTH, PREVIEW_HEIGHT));
        assert_eq!(st.get_telemetry_summary(), "1080p · L 2 · T 1 · G 1");
        assert_eq!(st.get_existing_cfg_files().row_count(), 1);
        assert_eq!(st.get_existing_cfg_files().row_data(0).unwrap(), "autoexec.cfg");

        let ui_weak = ui.as_weak();
        let dirs_card = dirs.clone();
        ui.on_card_action_clicked(move |module_id| {
            if let Some(ui) = ui_weak.upgrade() {
                if module_id.as_str() == "crosshair_creator" {
                    ui.set_show_binds_view(false);
                    refresh_existing_cfg_files(&ui, &dirs_card);
                    ui.set_show_crosshair_view(true);
                }
            }
        });

        ui.set_show_binds_view(true);
        ui.invoke_card_action_clicked("crosshair_creator".into());
        assert!(ui.get_show_crosshair_view());
        assert!(!ui.get_show_binds_view());

        st.set_cfg_dropdown_open(true);
        app_tray.invoke_open_tab(0);
        assert!(!ui.get_show_crosshair_view());
        assert!(!st.get_cfg_dropdown_open());
    }

    #[test]
    fn test_crosshair_params_undo_reset_and_save_cfg() {
        let temp = tempfile::tempdir().expect("Falha ao criar tempdir");
        let local_cfg = temp.path().join("local_cfg");
        let bkp_cfg = local_cfg.join("bkp");
        let cs2_cfg = temp.path().join("cs2_cfg");
        std::fs::create_dir_all(&local_cfg).unwrap();
        std::fs::create_dir_all(&cs2_cfg).unwrap();

        let dirs = BindDirectories::with_paths(&local_cfg, &bkp_cfg, &cs2_cfg);
        let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
        wire_crosshair_view(&ui, dirs);

        let st = ui.global::<CrosshairState>();
        assert!(!st.get_can_undo());

        st.set_length(5.5);
        st.invoke_param_changed();
        assert!(st.get_can_undo());
        assert_eq!(st.get_telemetry_summary(), "1080p · L 5.5 · T 1 · G 1");
        assert!(st.get_generated_cfg_text().contains("cl_crosshair_length 5.5"));

        st.invoke_apply_color_swatch(255, 106, 0);
        assert_eq!(st.get_color_r(), 255);
        assert_eq!(st.get_color_g(), 106);
        assert_eq!(st.get_color_b(), 0);

        st.invoke_apply_screen_height(1440.0);
        assert_eq!(st.get_screen_height(), 1440.0);
        assert_eq!(st.get_telemetry_summary(), "1440p · L 5.5 · T 1 · G 1");

        st.invoke_undo_clicked();
        assert_eq!(st.get_screen_height(), 1080.0);

        st.invoke_reset_clicked();
        assert_eq!(st.get_telemetry_summary(), "1080p · L 2 · T 1 · G 1");
        assert_eq!(st.get_color_r(), 0);
        assert_eq!(st.get_color_g(), 255);

        st.set_cfg_file_name("custom_mira.cfg".into());
        st.invoke_save_cfg_clicked();
        let saved_path = local_cfg.join("custom_mira.cfg");
        assert!(saved_path.is_file(), "Arquivo .cfg deve ser salvo no diretório local");
        let content = std::fs::read_to_string(&saved_path).unwrap();
        assert!(content.contains("cl_crosshairstyle 4"));
        assert!(
            (0..st.get_existing_cfg_files().row_count())
                .any(|i| st.get_existing_cfg_files().row_data(i).unwrap() == "custom_mira.cfg")
        );
    }

    #[test]
    fn test_crosshair_randomize_and_undo() {
        let temp = tempfile::tempdir().expect("Falha ao criar tempdir");
        let local_cfg = temp.path().join("local_cfg");
        let bkp_cfg = local_cfg.join("bkp");
        let cs2_cfg = temp.path().join("cs2_cfg");
        std::fs::create_dir_all(&local_cfg).unwrap();
        std::fs::create_dir_all(&cs2_cfg).unwrap();

        let dirs = BindDirectories::with_paths(&local_cfg, &bkp_cfg, &cs2_cfg);
        let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
        wire_crosshair_view(&ui, dirs);

        let st = ui.global::<CrosshairState>();
        st.invoke_apply_screen_height(1440.0);
        let before_cfg = st.get_generated_cfg_text();

        st.invoke_randomize_clicked();
        assert!(st.get_can_undo());
        assert_eq!(st.get_status_kind(), "success");
        assert_eq!(st.get_screen_height(), 1440.0);
        assert_ne!(st.get_generated_cfg_text(), before_cfg);

        st.invoke_undo_clicked();
        assert_eq!(st.get_generated_cfg_text(), before_cfg);
    }
}
