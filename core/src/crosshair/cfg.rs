use std::io;
use std::path::PathBuf;

use crate::binds::{
    restore_snapshot, save_latest_backup, validate_cfg_file_name, write_cfg_to_targets,
    BindDirectories,
};
use crate::CoreError;

use super::model::{Crosshair, CrosshairStyle, OutlineMode};

const CROSSHAIR_SECTION_HEADER: &str = "// --- Crosshair / Scopes (CounterRush) ---";

const MANAGED_CROSSHAIR_CVARS: &[&str] = &[
    "cl_crosshairstyle",
    "cl_crosshair_length",
    "cl_crosshair_gap",
    "cl_crosshair_thickness",
    "cl_crosshair_screen_height",
    "cl_crosshaircolor_r",
    "cl_crosshaircolor_g",
    "cl_crosshaircolor_b",
    "cl_crosshaircolor_a",
    "cl_crosshair_drawoutline",
    "cl_crosshairoutline_r",
    "cl_crosshairoutline_g",
    "cl_crosshairoutline_b",
    "cl_crosshairoutline_a",
    "cl_crosshair_outlinethickness",
    "cl_crosshairdot",
    "cl_crosshair_t",
    "cl_crosshair_recoil",
    "cl_crosshair_dynamic_spread_limit",
    "cl_crosshair_dynamic_splitdist",
    "cl_crosshair_dynamic_splitalpha_innermod",
    "cl_crosshair_dynamic_splitalpha_outermod",
    "cl_crosshair_dynamic_maxdist_splitratio",
    "cl_crosshair_sniper_width",
    "cl_crosshair_sniper_show_normal_inaccuracy",
    "cl_crosshair_friendly_warning",
    "cl_ironsight_dot_scale",
    "cl_ironsight_usecrosshaircolor",
    "cl_show_observer_crosshair",
    "cl_observed_bot_crosshair",
    "apply_crosshair_code",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrosshairCfgSaveReport {
    pub file_name: String,
    pub local_path: PathBuf,
    pub cs2_path: PathBuf,
    pub backup_path: Option<PathBuf>,
    pub created_new: bool,
    pub synced_to_cs2_global: bool,
    pub cs2_sync_warning: Option<String>,
}

fn b01(value: bool) -> u8 {
    if value {
        1
    } else {
        0
    }
}

fn trim_f(value: f32) -> String {
    let rounded = if value.is_finite() {
        (value * 1000.0).round() / 1000.0
    } else {
        0.0
    };
    let normalized = if rounded == -0.0 { 0.0 } else { rounded };
    let formatted = format!("{normalized:.3}");
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn collect_crosshair_commands(crosshair: &Crosshair) -> Vec<String> {
    let mut x = crosshair.clone();
    x.clamp_fields();

    let mut lines = vec![
        format!("cl_crosshairstyle \"{}\"", x.style.as_u8()),
        format!("cl_crosshair_length \"{}\"", trim_f(x.length)),
        format!("cl_crosshair_gap \"{}\"", trim_f(x.gap)),
        format!("cl_crosshair_thickness \"{}\"", trim_f(x.thickness)),
        format!("cl_crosshair_screen_height \"{}\"", trim_f(x.screen_height)),
        format!("cl_crosshaircolor_r \"{}\"", x.color_r),
        format!("cl_crosshaircolor_g \"{}\"", x.color_g),
        format!("cl_crosshaircolor_b \"{}\"", x.color_b),
        format!("cl_crosshaircolor_a \"{}\"", x.color_a),
        format!("cl_crosshair_drawoutline \"{}\"", x.outline.as_u8()),
        format!("cl_crosshairoutline_r \"{}\"", x.outline_r),
        format!("cl_crosshairoutline_g \"{}\"", x.outline_g),
        format!("cl_crosshairoutline_b \"{}\"", x.outline_b),
        format!("cl_crosshairoutline_a \"{}\"", x.outline_a),
        format!(
            "cl_crosshair_outlinethickness \"{}\"",
            trim_f(x.outlinethickness)
        ),
        format!("cl_crosshairdot \"{}\"", b01(x.dot)),
        format!("cl_crosshair_t \"{}\"", b01(x.t_style)),
        format!("cl_crosshair_recoil \"{}\"", b01(x.follow_recoil)),
        format!(
            "cl_crosshair_dynamic_spread_limit \"{}\"",
            trim_f(x.dynamic_spread_limit)
        ),
        format!(
            "cl_crosshair_dynamic_splitdist \"{}\"",
            trim_f(x.dynamic_splitdist)
        ),
        format!(
            "cl_crosshair_dynamic_splitalpha_innermod \"{}\"",
            trim_f(x.dynamic_splitalpha_innermod)
        ),
        format!(
            "cl_crosshair_dynamic_splitalpha_outermod \"{}\"",
            trim_f(x.dynamic_splitalpha_outermod)
        ),
        format!(
            "cl_crosshair_dynamic_maxdist_splitratio \"{}\"",
            trim_f(x.dynamic_maxdist_splitratio)
        ),
        format!("cl_crosshair_sniper_width \"{}\"", trim_f(x.sniper_width)),
        format!(
            "cl_crosshair_sniper_show_normal_inaccuracy \"{}\"",
            b01(x.sniper_show_normal_inaccuracy)
        ),
        format!(
            "cl_crosshair_friendly_warning \"{}\"",
            b01(x.friendly_warning)
        ),
        format!(
            "cl_ironsight_dot_scale \"{}\"",
            trim_f(x.ironsight_dot_scale)
        ),
        format!(
            "cl_ironsight_usecrosshaircolor \"{}\"",
            b01(x.ironsight_use_crosshair_color)
        ),
        format!(
            "cl_show_observer_crosshair \"{}\"",
            x.show_observer_crosshair
        ),
        format!(
            "cl_observed_bot_crosshair \"{}\"",
            x.observed_bot_crosshair
        ),
    ];

    let code = x.share_code.trim();
    if !code.is_empty() {
        lines.push(format!("apply_crosshair_code \"{code}\""));
    }

    lines
}

/// Formata a configuração de mira como bloco de comandos `.cfg` do CS2.
pub fn format_crosshair_cfg(crosshair: &Crosshair) -> String {
    let commands = collect_crosshair_commands(crosshair);
    let mut out = String::from(CROSSHAIR_SECTION_HEADER);
    out.push('\n');
    for line in commands {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Formata os comandos de mira em uma única linha separada por `; ` para uso direto no console do CS2.
pub fn format_crosshair_console_oneline(crosshair: &Crosshair) -> String {
    collect_crosshair_commands(crosshair).join("; ")
}

fn tokenize_cfg_line(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '/' && !in_quotes && chars.peek() == Some(&'/') {
            break;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
            continue;
        }
        if ch.is_whitespace() && !in_quotes {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn split_cfg_statements(content: &str) -> Vec<Vec<String>> {
    let mut statements = Vec::new();
    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        let mut current_tokens = Vec::new();
        for token in tokenize_cfg_line(trimmed) {
            if token == ";" {
                if !current_tokens.is_empty() {
                    statements.push(std::mem::take(&mut current_tokens));
                }
            } else if let Some(stripped) = token.strip_suffix(';') {
                if !stripped.is_empty() {
                    current_tokens.push(stripped.to_string());
                }
                if !current_tokens.is_empty() {
                    statements.push(std::mem::take(&mut current_tokens));
                }
            } else {
                current_tokens.push(token);
            }
        }
        if !current_tokens.is_empty() {
            statements.push(current_tokens);
        }
    }
    statements
}

fn parse_bool_token(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => raw.trim().parse::<f32>().ok().map(|v| v != 0.0),
    }
}

/// Faz o parsing de comandos de mira em um conteúdo `.cfg` retornando a struct `Crosshair`.
pub fn parse_crosshair_from_cfg(content: &str) -> Crosshair {
    let mut crosshair = Crosshair::default();

    for tokens in split_cfg_statements(content) {
        if tokens.len() < 2 {
            continue;
        }
        let key = tokens[0].to_ascii_lowercase();
        let val = tokens[1].trim();

        match key.as_str() {
            "cl_crosshairstyle" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.style = CrosshairStyle::from_u8(v.clamp(0, 255) as u8);
                }
            }
            "cl_crosshair_length" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.length = v;
                }
            }
            "cl_crosshair_gap" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.gap = v;
                }
            }
            "cl_crosshair_thickness" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.thickness = v;
                }
            }
            "cl_crosshair_screen_height" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.screen_height = v;
                }
            }
            "cl_crosshaircolor_r" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.color_r = v.clamp(0, 255) as u8;
                }
            }
            "cl_crosshaircolor_g" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.color_g = v.clamp(0, 255) as u8;
                }
            }
            "cl_crosshaircolor_b" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.color_b = v.clamp(0, 255) as u8;
                }
            }
            "cl_crosshaircolor_a" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.color_a = v.clamp(0, 255) as u8;
                }
            }
            "cl_crosshair_drawoutline" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.outline = OutlineMode::from_u8(v.clamp(0, 255) as u8);
                }
            }
            "cl_crosshairoutline_r" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.outline_r = v.clamp(0, 255) as u8;
                }
            }
            "cl_crosshairoutline_g" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.outline_g = v.clamp(0, 255) as u8;
                }
            }
            "cl_crosshairoutline_b" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.outline_b = v.clamp(0, 255) as u8;
                }
            }
            "cl_crosshairoutline_a" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.outline_a = v.clamp(0, 255) as u8;
                }
            }
            "cl_crosshair_outlinethickness" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.outlinethickness = v;
                }
            }
            "cl_crosshairdot" => {
                if let Some(v) = parse_bool_token(val) {
                    crosshair.dot = v;
                }
            }
            "cl_crosshair_t" => {
                if let Some(v) = parse_bool_token(val) {
                    crosshair.t_style = v;
                }
            }
            "cl_crosshair_recoil" => {
                if let Some(v) = parse_bool_token(val) {
                    crosshair.follow_recoil = v;
                }
            }
            "cl_crosshair_dynamic_spread_limit" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.dynamic_spread_limit = v;
                }
            }
            "cl_crosshair_dynamic_splitdist" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.dynamic_splitdist = v;
                }
            }
            "cl_crosshair_dynamic_splitalpha_innermod" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.dynamic_splitalpha_innermod = v;
                }
            }
            "cl_crosshair_dynamic_splitalpha_outermod" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.dynamic_splitalpha_outermod = v;
                }
            }
            "cl_crosshair_dynamic_maxdist_splitratio" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.dynamic_maxdist_splitratio = v;
                }
            }
            "cl_crosshair_sniper_width" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.sniper_width = v;
                }
            }
            "cl_crosshair_sniper_show_normal_inaccuracy" => {
                if let Some(v) = parse_bool_token(val) {
                    crosshair.sniper_show_normal_inaccuracy = v;
                }
            }
            "cl_crosshair_friendly_warning" => {
                if let Some(v) = parse_bool_token(val) {
                    crosshair.friendly_warning = v;
                }
            }
            "cl_ironsight_dot_scale" => {
                if let Ok(v) = val.parse::<f32>() {
                    crosshair.ironsight_dot_scale = v;
                }
            }
            "cl_ironsight_usecrosshaircolor" => {
                if let Some(v) = parse_bool_token(val) {
                    crosshair.ironsight_use_crosshair_color = v;
                }
            }
            "cl_show_observer_crosshair" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.show_observer_crosshair = v;
                }
            }
            "cl_observed_bot_crosshair" => {
                if let Ok(v) = val.parse::<i32>() {
                    crosshair.observed_bot_crosshair = v;
                }
            }
            "apply_crosshair_code" => {
                crosshair.share_code = tokens[1..].join(" ");
            }
            _ => {}
        }
    }

    crosshair.clamp_fields();
    crosshair
}

fn is_managed_crosshair_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed == CROSSHAIR_SECTION_HEADER {
        return true;
    }
    let tokens = tokenize_cfg_line(trimmed);
    let Some(first) = tokens.first() else {
        return false;
    };
    let lower = first.to_ascii_lowercase();
    MANAGED_CROSSHAIR_CVARS.contains(&lower.as_str())
}

/// Atualiza ou insere o bloco de mira em um arquivo `.cfg` preservando binds e outros comandos existentes.
pub fn upsert_crosshair_in_cfg_content(existing: &str, crosshair: &Crosshair) -> String {
    let mut kept: Vec<String> = existing
        .lines()
        .filter(|line| !is_managed_crosshair_line(line))
        .map(str::to_string)
        .collect();

    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }

    let crosshair_block = format_crosshair_cfg(crosshair);
    if kept.is_empty() {
        return crosshair_block;
    }

    let mut out = kept.join("\n");
    out.push_str("\n\n");
    out.push_str(&crosshair_block);
    out
}

fn save_crosshair_cfg_in_dirs(
    dirs: &BindDirectories,
    nome_config: &str,
    crosshair: &Crosshair,
) -> Result<CrosshairCfgSaveReport, CoreError> {
    let file_name = validate_cfg_file_name(nome_config)?;
    let local_path = dirs.local_cfg_dir.join(&file_name);
    let cs2_path = dirs.cs2_cfg_dir.join(&file_name);

    let existing_source = if local_path.is_file() {
        Some(local_path.as_path())
    } else if cs2_path.is_file() {
        Some(cs2_path.as_path())
    } else {
        None
    };

    let (backup_path, content, created_new) = match existing_source {
        Some(src) => {
            let bkp = save_latest_backup(src, &dirs.backup_dir, &file_name)?;
            let current = std::fs::read_to_string(src)?;
            let updated = upsert_crosshair_in_cfg_content(&current, crosshair);
            (Some(bkp), updated, false)
        }
        None => (None, format_crosshair_cfg(crosshair), true),
    };

    write_cfg_to_targets(&local_path, &cs2_path, content.as_bytes())?;

    Ok(CrosshairCfgSaveReport {
        file_name,
        local_path,
        cs2_path,
        backup_path,
        created_new,
        synced_to_cs2_global: true,
        cs2_sync_warning: None,
    })
}

/// Salva ou atualiza os comandos da mira em `config\cfg` e no diretório global do CS2,
/// aplicando fallback local seguro se o diretório do jogo não estiver acessível.
pub fn save_crosshair_to_cfg_with_local_fallback(
    dirs: &BindDirectories,
    nome_config: &str,
    crosshair: &Crosshair,
) -> Result<CrosshairCfgSaveReport, CoreError> {
    let file_name = validate_cfg_file_name(nome_config)?;
    let local_path = dirs.local_cfg_dir.join(&file_name);
    let backup_path = dirs.backup_dir.join(&file_name);

    let prev_local_bytes = std::fs::read(&local_path).ok();
    let prev_backup_bytes = std::fs::read(&backup_path).ok();

    match save_crosshair_cfg_in_dirs(dirs, nome_config, crosshair) {
        Ok(report) => Ok(report),
        Err(CoreError::Io(ref io_err))
            if matches!(
                io_err.kind(),
                io::ErrorKind::PermissionDenied
                    | io::ErrorKind::NotFound
                    | io::ErrorKind::AlreadyExists
            ) && dirs.local_cfg_dir != dirs.cs2_cfg_dir =>
        {
            restore_snapshot(&local_path, prev_local_bytes);
            restore_snapshot(&backup_path, prev_backup_bytes);

            let warning = format!(
                "Salvo em config\\cfg (sem acesso ao diretório global do CS2: {io_err})"
            );
            let local_only_dirs = BindDirectories::with_paths(
                &dirs.local_cfg_dir,
                &dirs.backup_dir,
                &dirs.local_cfg_dir,
            );
            let mut report = save_crosshair_cfg_in_dirs(&local_only_dirs, nome_config, crosshair)?;
            report.cs2_path = dirs.cs2_cfg_dir.join(&report.file_name);
            report.synced_to_cs2_global = false;
            report.cs2_sync_warning = Some(warning);
            Ok(report)
        }
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_and_parse_roundtrip_all_fields() {
        let original = Crosshair {
            style: CrosshairStyle::StaticCrossShotFeedback,
            length: 3.5,
            gap: -2.25,
            thickness: 1.5,
            screen_height: 960.0,
            color_r: 255,
            color_g: 106,
            color_b: 0,
            color_a: 210,
            outline: OutlineMode::Half,
            outline_r: 12,
            outline_g: 24,
            outline_b: 36,
            outline_a: 180,
            outlinethickness: 1.5,
            dot: true,
            t_style: true,
            follow_recoil: false,
            dynamic_spread_limit: 120.5,
            dynamic_splitdist: 6.5,
            dynamic_splitalpha_innermod: 0.45,
            dynamic_splitalpha_outermod: 0.85,
            dynamic_maxdist_splitratio: 0.65,
            sniper_width: 2.5,
            sniper_show_normal_inaccuracy: true,
            friendly_warning: false,
            ironsight_dot_scale: 1.4,
            ironsight_use_crosshair_color: true,
            show_observer_crosshair: 1,
            observed_bot_crosshair: 2,
            share_code: "CSGf8YDobjep5Bk3LiFQUu8ZupRL26TnO4diZ9Z9EcVeyk".to_string(),
        };

        let cfg = format_crosshair_cfg(&original);
        assert!(cfg.contains("cl_crosshair_length \"3.5\""));
        assert!(cfg.contains("cl_crosshair_gap \"-2.25\""));
        assert!(cfg.contains("cl_crosshair_thickness \"1.5\""));
        assert!(cfg.contains("cl_crosshair_outlinethickness \"1.5\""));
        assert!(cfg.contains("cl_crosshair_drawoutline \"2\""));
        assert!(cfg.contains("apply_crosshair_code \"CSGf8YDobjep5Bk3LiFQUu8ZupRL26TnO4diZ9Z9EcVeyk\""));
        assert!(!cfg.contains("cl_crosshairsize"));
        assert!(!cfg.contains("cl_crosshairgap"));
        assert!(!cfg.contains("cl_crosshairthickness"));

        let parsed = parse_crosshair_from_cfg(&cfg);
        assert_eq!(parsed, original);
    }

    #[test]
    fn test_upsert_preserves_existing_binds_and_replaces_old_crosshair() {
        let existing = "\
// Minhas binds
bind \"v\" \"+jump\"
cl_crosshairstyle \"4\"
cl_crosshair_length \"9\"
apply_crosshair_code \"OLD\"
alias \"+jt\" \"+jump\"
";
        let crosshair = Crosshair {
            style: CrosshairStyle::DynamicQuad,
            length: 4.0,
            ..Crosshair::default()
        };

        let updated = upsert_crosshair_in_cfg_content(existing, &crosshair);
        assert!(updated.contains("bind \"v\" \"+jump\""));
        assert!(updated.contains("alias \"+jt\" \"+jump\""));
        assert_eq!(updated.matches("cl_crosshairstyle").count(), 1);
        assert!(updated.contains("cl_crosshairstyle \"7\""));
        assert!(updated.contains("cl_crosshair_length \"4\""));
        assert!(!updated.contains("apply_crosshair_code \"OLD\""));
    }

    #[test]
    fn test_save_cfg_creates_backups_and_falls_back_locally() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let local = tmp.path().join("local_cfg");
        let bkp = local.join("bkp");
        let cs2 = tmp.path().join("cs2_cfg");
        std::fs::create_dir_all(&cs2).unwrap();

        let dirs = BindDirectories::with_paths(&local, &bkp, &cs2);
        let initial = Crosshair::default();
        let report1 =
            save_crosshair_to_cfg_with_local_fallback(&dirs, "crosshair", &initial).unwrap();
        assert!(report1.created_new);
        assert!(report1.synced_to_cs2_global);
        assert!(report1.local_path.is_file());
        assert!(report1.cs2_path.is_file());

        std::fs::write(&report1.local_path, "bind \"f\" \"+lookatweapon\"\ncl_crosshair_length \"8\"\n")
            .unwrap();
        let edited = Crosshair {
            length: 5.5,
            ..Crosshair::default()
        };
        let report2 =
            save_crosshair_to_cfg_with_local_fallback(&dirs, "crosshair.cfg", &edited).unwrap();
        assert!(!report2.created_new);
        assert!(report2.backup_path.as_ref().is_some_and(|p| p.is_file()));

        let saved_content = std::fs::read_to_string(&report2.cs2_path).unwrap();
        assert!(saved_content.contains("bind \"f\" \"+lookatweapon\""));
        assert!(saved_content.contains("cl_crosshair_length \"5.5\""));

        let blocker_file = tmp.path().join("cs2_blocker");
        std::fs::write(&blocker_file, b"blocked").unwrap();
        let blocked_cs2 = blocker_file.join("cfg");
        let fallback_dirs = BindDirectories::with_paths(&local, &bkp, &blocked_cs2);
        let report3 =
            save_crosshair_to_cfg_with_local_fallback(&fallback_dirs, "autoexec.cfg", &edited)
                .unwrap();
        assert!(!report3.synced_to_cs2_global);
        assert!(report3.cs2_sync_warning.is_some());
        assert!(report3.local_path.is_file());
    }
}
