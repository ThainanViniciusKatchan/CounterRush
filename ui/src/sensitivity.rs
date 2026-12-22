use std::rc::Rc;

use counterrush_core::{
    calculate_cs2_sensitivity, format_cs2_sensitivity, parse_sensitivity_input, windows_api,
    SourceGame,
};
use slint::{ComponentHandle, Timer, TimerMode};

use crate::i18n::{self, UiLanguage};
use crate::{MainWindow, SensitivityState};

#[derive(Clone, Copy)]
pub struct SensitivityController;

impl SensitivityController {
    pub fn refresh_for_language(&self, ui: &MainWindow, lang: UiLanguage) {
        recalculate_state(ui, lang);
    }
}

fn current_language(ui: &MainWindow) -> UiLanguage {
    UiLanguage::from_code(ui.get_active_language().as_str())
}

fn recalculate_state(ui: &MainWindow, lang: UiLanguage) {
    let st = ui.global::<SensitivityState>();
    let game = SourceGame::from_index(st.get_source_game_index());
    let raw_sens = st.get_source_sens_text().to_string();
    let raw_source_dpi = st.get_source_dpi_text().to_string();
    let raw_target_dpi = st.get_target_dpi_text().to_string();
    let same_dpi = st.get_same_dpi();
    let raw_r6_mult = st.get_r6_multiplier_text().to_string();

    st.set_sens_input_hint(i18n::sensitivity_input_hint(lang, game).into());
    st.set_game_note(i18n::sensitivity_game_note(lang, game).into());

    match parse_sensitivity_input(
        game,
        &raw_sens,
        &raw_source_dpi,
        &raw_target_dpi,
        same_dpi,
        &raw_r6_mult,
    )
    .and_then(|input| calculate_cs2_sensitivity(&input))
    {
        Ok(res) => {
            st.set_has_result(true);
            st.set_error_message("".into());
            st.set_cs2_sens_display(format_cs2_sensitivity(res.cs2_sensitivity).into());
            st.set_cs2_edpi_display(format!("{:.0}", res.cs2_edpi.round()).into());
            st.set_cm_360_display(format!("{:.2} cm", res.cm_per_360).into());
            st.set_in_360_display(format!("{:.2} in", res.in_per_360).into());
            st.set_console_command(res.console_command.into());
        }
        Err(err) => {
            st.set_has_result(false);
            st.set_error_message(i18n::sensitivity_validation_error(lang, err).into());
            st.set_cs2_sens_display("—".into());
            st.set_cs2_edpi_display("—".into());
            st.set_cm_360_display("—".into());
            st.set_in_360_display("—".into());
            st.set_console_command("sensitivity —".into());
        }
    }
}

pub fn wire_sensitivity_view(main_window: &MainWindow) -> SensitivityController {
    let feedback_timer = Rc::new(Timer::default());
    let st = main_window.global::<SensitivityState>();

    let ui_weak = main_window.as_weak();
    let timer_for_game = Rc::clone(&feedback_timer);
    st.on_game_selected(move |idx| {
        if let Some(ui) = ui_weak.upgrade() {
            let game = SourceGame::from_index(idx);
            let s = ui.global::<SensitivityState>();
            s.set_source_game_index(game.index());
            s.set_source_sens_text(game.default_sensitivity_text().into());
            s.set_feedback_message("".into());
            timer_for_game.stop();
            recalculate_state(&ui, current_language(&ui));
        }
    });

    let ui_weak = main_window.as_weak();
    let timer_for_inputs = Rc::clone(&feedback_timer);
    st.on_inputs_changed(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let s = ui.global::<SensitivityState>();
            if s.get_same_dpi() {
                s.set_target_dpi_text(s.get_source_dpi_text());
            }
            s.set_feedback_message("".into());
            timer_for_inputs.stop();
            recalculate_state(&ui, current_language(&ui));
        }
    });

    let ui_weak = main_window.as_weak();
    let timer_for_dpi = Rc::clone(&feedback_timer);
    st.on_dpi_preset_clicked(move |dpi_val| {
        if let Some(ui) = ui_weak.upgrade() {
            let s = ui.global::<SensitivityState>();
            s.set_source_dpi_text(dpi_val.clone());
            if s.get_same_dpi() {
                s.set_target_dpi_text(dpi_val);
            }
            s.set_feedback_message("".into());
            timer_for_dpi.stop();
            recalculate_state(&ui, current_language(&ui));
        }
    });

    let ui_weak = main_window.as_weak();
    let timer_for_same = Rc::clone(&feedback_timer);
    st.on_same_dpi_toggled(move |same| {
        if let Some(ui) = ui_weak.upgrade() {
            let s = ui.global::<SensitivityState>();
            s.set_same_dpi(same);
            if same {
                s.set_target_dpi_text(s.get_source_dpi_text());
            }
            s.set_feedback_message("".into());
            timer_for_same.stop();
            recalculate_state(&ui, current_language(&ui));
        }
    });

    let ui_weak = main_window.as_weak();
    let timer_for_copy = Rc::clone(&feedback_timer);
    st.on_copy_command_clicked(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let lang = current_language(&ui);
            let s = ui.global::<SensitivityState>();
            if !s.get_has_result() {
                return;
            }
            let cmd = s.get_console_command().to_string();
            match windows_api::set_clipboard_text(&cmd) {
                Ok(()) => {
                    s.set_feedback_is_error(false);
                    let msg = i18n::sensitivity_command_copied(lang, &cmd);
                    s.set_feedback_message(msg.clone().into());
                    ui.set_status_message(msg.into());
                }
                Err(_) => {
                    s.set_feedback_is_error(true);
                    let msg = i18n::sensitivity_copy_failed(lang);
                    s.set_feedback_message(msg.into());
                    ui.set_status_message(msg.into());
                }
            }
            let ui_clear = ui.as_weak();
            timer_for_copy.start(
                TimerMode::SingleShot,
                std::time::Duration::from_secs(3),
                move || {
                    if let Some(ui) = ui_clear.upgrade() {
                        ui.global::<SensitivityState>().set_feedback_message("".into());
                    }
                },
            );
        }
    });

    recalculate_state(main_window, current_language(main_window));

    SensitivityController
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sensitivity_view_wiring_and_game_switching() {
        let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
        let ctrl = wire_sensitivity_view(&ui);

        let st = ui.global::<SensitivityState>();
        assert!(st.get_has_result());
        assert_eq!(st.get_cs2_sens_display(), "1.2727");
        assert_eq!(st.get_console_command(), "sensitivity 1.2727");
        assert_eq!(st.get_cm_360_display(), "40.82 cm");

        st.invoke_game_selected(SourceGame::RainbowSixSiege.index());
        assert_eq!(st.get_source_sens_text(), "10");
        assert_eq!(st.get_cs2_sens_display(), "2.6044");

        st.set_r6_multiplier_text("0.002".into());
        st.set_source_sens_text("100".into());
        st.invoke_inputs_changed();
        assert_eq!(st.get_cs2_sens_display(), "2.6044");

        st.invoke_game_selected(SourceGame::CrossFire.index());
        assert_eq!(st.get_cs2_sens_display(), "2");
        assert_eq!(st.get_console_command(), "sensitivity 2");

        st.invoke_game_selected(SourceGame::Pubg.index());
        st.set_source_sens_text("50".into());
        st.invoke_inputs_changed();
        assert_eq!(st.get_cs2_sens_display(), "2.0202");

        st.invoke_game_selected(SourceGame::Fortnite.index());
        assert_eq!(st.get_cs2_sens_display(), "2.0202");

        st.invoke_same_dpi_toggled(false);
        st.set_target_dpi_text("1600".into());
        st.invoke_inputs_changed();
        assert_eq!(st.get_cs2_sens_display(), "1.0101");
        assert_eq!(st.get_cm_360_display(), "25.72 cm");

        st.set_source_sens_text("abc".into());
        st.invoke_inputs_changed();
        assert!(!st.get_has_result());
        assert!(!st.get_error_message().is_empty());

        ctrl.refresh_for_language(&ui, UiLanguage::EnUs);
        assert!(st.get_error_message().contains("Invalid"));
    }
}
