pub mod cfg;
pub mod model;
pub mod renderer;

pub use cfg::{
    format_crosshair_cfg, format_crosshair_console_oneline, parse_crosshair_from_cfg,
    save_crosshair_to_cfg_with_local_fallback, upsert_crosshair_in_cfg_content,
    CrosshairCfgSaveReport,
};
pub use model::{Crosshair, CrosshairStyle, OutlineMode};
pub use renderer::{
    render_crosshair_preview, PreviewBackground, PreviewMode, PreviewOptions, RenderedCrosshair,
};
