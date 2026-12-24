slint::include_modules!();

mod crosshair_standalone {
    include!(concat!(env!("OUT_DIR"), "/crosshair_window.rs"));
}

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PlatformError, WindowAdapter, WindowEvent};
use slint::private_unstable_api::re_exports::{
    BasicBorderRectangle, BorderRectangle, Brush, Clip, ComplexText, Flickable, ItemRc,
    ItemTreeRc, LogicalPoint, Opacity, Orientation, Path as SlintPath, Rectangle, SimpleText,
    TextInput, TextOverflow, TextWrap, TouchArea, WindowInner, ensure_item_tree_instantiated,
};
use slint::{
    ComponentHandle, LogicalPosition, ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, Once};

static PLATFORM_INIT: Once = Once::new();
static TEST_SERIALIZE: Mutex<()> = Mutex::new(());

thread_local! {
    static WINDOW: Rc<MinimalSoftwareWindow> =
        MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
}

struct HeadlessPlatform;

impl Platform for HeadlessPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(WINDOW.with(|w| w.clone()))
    }
}

fn ensure_platform() -> Rc<MinimalSoftwareWindow> {
    PLATFORM_INIT.call_once(|| {
        let _ = slint::platform::set_platform(Box::new(HeadlessPlatform));
    });
    WINDOW.with(|w| w.clone())
}

fn render_at(window: &Rc<MinimalSoftwareWindow>, width: u32, height: u32) -> Vec<Rgb8Pixel> {
    window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window.set_size(PhysicalSize::new(width, height));
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    let mut buf = vec![Rgb8Pixel::new(0, 0, 0); (width * height) as usize];
    window.draw_if_needed(|renderer| {
        renderer.render(buf.as_mut_slice(), width as usize);
    });
    buf
}

#[derive(Clone, Copy, Debug)]
struct RectF {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl RectF {
    fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    fn right(self) -> f32 {
        self.x + self.w
    }

    fn bottom(self) -> f32 {
        self.y + self.h
    }

    fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }

    fn area(self) -> f32 {
        self.w.max(0.0) * self.h.max(0.0)
    }

    fn intersect(self, other: Self) -> Option<Self> {
        let x1 = self.x.max(other.x);
        let y1 = self.y.max(other.y);
        let x2 = self.right().min(other.right());
        let y2 = self.bottom().min(other.bottom());
        if x2 > x1 && y2 > y1 {
            Some(Self::new(x1, y1, x2 - x1, y2 - y1))
        } else {
            None
        }
    }
}

const DESIGN_TOKENS_RGB: [(u8, u8, u8, &str); 14] = [
    (0x08, 0x0D, 0x14, "bg.canvas (#080D14)"),
    (0x0B, 0x12, 0x1C, "bg.sidebar (#0B121C)"),
    (0x11, 0x1B, 0x28, "bg.surface (#111B28)"),
    (0x17, 0x23, 0x33, "bg.elevated (#172333)"),
    (0x26, 0x35, 0x48, "border.subtle (#263548)"),
    (0xF2, 0xF6, 0xFA, "text.primary (#F2F6FA)"),
    (0xA6, 0xB4, 0xC5, "text.secondary (#A6B4C5)"),
    (0x71, 0x81, 0x97, "text.muted (#718197)"),
    (0xB7, 0xF5, 0x2A, "accent.primary (#B7F52A)"),
    (0xC9, 0xFF, 0x4C, "accent.hover (#C9FF4C)"),
    (0x55, 0xD6, 0x9E, "status.success (#55D69E)"),
    (0xF4, 0xB8, 0x4A, "status.warning (#F4B84A)"),
    (0xF1, 0x6B, 0x72, "status.danger (#F16B72)"),
    (0x83, 0x95, 0xAA, "chart.secondary (#8395AA)"),
];

const LEGACY_FORBIDDEN_RGB: [(u8, u8, u8, &str); 6] = [
    (0xFF, 0x6A, 0x00, "#FF6A00"),
    (0x00, 0xA3, 0xFF, "#00A3FF"),
    (0x0B, 0x0F, 0x17, "#0B0F17"),
    (0x92, 0x40, 0x0E, "#92400E"),
    (0x7F, 0x1D, 0x1D, "#7F1D1D"),
    (0x06, 0x5F, 0x46, "#065F46"),
];

fn is_design_token_rgb(r: u8, g: u8, b: u8) -> bool {
    DESIGN_TOKENS_RGB
        .iter()
        .any(|&(tr, tg, tb, _)| tr == r && tg == g && tb == b)
}

fn check_brush_tokens(
    brush: &Brush,
    role: &str,
    rect: RectF,
    allow_crosshair_swatch: bool,
    scenario: &str,
    violations: &mut Vec<String>,
) {
    if brush.is_transparent() {
        return;
    }
    let color = brush.color();
    if color.alpha() == 0 {
        return;
    }
    let (r, g, b) = (color.red(), color.green(), color.blue());
    if is_design_token_rgb(r, g, b) {
        return;
    }
    if allow_crosshair_swatch && rect.w <= 26.0 && rect.h <= 22.0 {
        return;
    }
    violations.push(format!(
        "[{scenario}] Suite 3 (Token): {role} com cor fora da paleta DESIGN.md: #{r:02X}{g:02X}{b:02X} (alpha={}) em ({:.1}, {:.1}, {:.1}x{:.1})",
        color.alpha(),
        rect.x,
        rect.y,
        rect.w,
        rect.h
    ));
}

#[derive(Clone, Copy)]
struct AncestorCtx {
    clip: RectF,
    flickable_viewport: Option<(RectF, f32, f32)>,
    hidden_by_opacity: bool,
    in_std_scrollbar: bool,
    overlay_layer: u32,
}

#[derive(Clone)]
struct CollectedItem {
    item_rc: ItemRc,
    parent_id: usize,
    node_id: usize,
    depth: usize,
    abs_rect: RectF,
    local_w: f32,
    local_h: f32,
    ctx: AncestorCtx,
    kind: ItemKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ItemKind {
    Window,
    Rectangle,
    BasicBorderRectangle,
    BorderRectangle,
    ComplexText,
    SimpleText,
    TouchArea,
    Flickable,
    TextInput,
    Path,
    Other,
}

#[derive(Clone, Copy)]
struct ScenarioMeta<'a> {
    name: &'a str,
    win_w: u32,
    win_h: u32,
    has_shell: bool,
    has_modal_or_overlay: bool,
    allow_crosshair_swatches: bool,
    expect_accent_cta_pixels: bool,
}

fn item_abs_rect(item: &ItemRc) -> (RectF, f32, f32) {
    let geom = item.geometry();
    let origin = item.map_to_window(geom.origin);
    let max_pt = item.map_to_window(LogicalPoint::new(
        geom.origin.x + geom.width(),
        geom.origin.y + geom.height(),
    ));
    let w = (max_pt.x - origin.x).max(0.0);
    let h = (max_pt.y - origin.y).max(0.0);
    (RectF::new(origin.x, origin.y, w, h), geom.width(), geom.height())
}

fn classify_item(item: &ItemRc) -> ItemKind {
    if item.downcast::<ComplexText>().is_some() {
        ItemKind::ComplexText
    } else if item.downcast::<SimpleText>().is_some() {
        ItemKind::SimpleText
    } else if item.downcast::<TouchArea>().is_some() {
        ItemKind::TouchArea
    } else if item.downcast::<BasicBorderRectangle>().is_some() {
        ItemKind::BasicBorderRectangle
    } else if item.downcast::<BorderRectangle>().is_some() {
        ItemKind::BorderRectangle
    } else if item.downcast::<Rectangle>().is_some() {
        ItemKind::Rectangle
    } else if item.downcast::<Flickable>().is_some() {
        ItemKind::Flickable
    } else if item.downcast::<TextInput>().is_some() {
        ItemKind::TextInput
    } else if item.downcast::<SlintPath>().is_some() {
        ItemKind::Path
    } else {
        ItemKind::Other
    }
}

fn is_std_scrollbar_child(item: &ItemRc, flickable_rect: RectF) -> bool {
    let target = if item.downcast::<Clip>().is_some() {
        match item.first_child() {
            Some(c) => c,
            None => return false,
        }
    } else {
        item.clone()
    };
    if target.downcast::<BasicBorderRectangle>().is_none()
        && target.downcast::<Rectangle>().is_none()
    {
        return false;
    }
    let (abs_rect, _, _) = item_abs_rect(&target);
    let is_vbar = abs_rect.w <= 18.0
        && (abs_rect.right() - flickable_rect.right()).abs() <= 4.0
        && (abs_rect.y - flickable_rect.y).abs() <= 4.0;
    let is_hbar = abs_rect.h <= 18.0
        && (abs_rect.bottom() - flickable_rect.bottom()).abs() <= 4.0
        && (abs_rect.x - flickable_rect.x).abs() <= 4.0;
    is_vbar || is_hbar
}

fn collect_tree(
    root_tree: &ItemTreeRc,
    win_w: f32,
    win_h: f32,
) -> Vec<CollectedItem> {
    ensure_item_tree_instantiated(root_tree);
    let root_rc = ItemRc::new_root(root_tree.clone());
    let mut out = Vec::with_capacity(512);

    fn walk(
        item: &ItemRc,
        parent_id: usize,
        depth: usize,
        win_w: f32,
        win_h: f32,
        ctx: AncestorCtx,
        next_overlay_layer: &mut u32,
        out: &mut Vec<CollectedItem>,
    ) {
        let node_id = out.len();
        let (abs_rect, local_w, local_h) = item_abs_rect(item);
        let kind = if depth == 0 {
            ItemKind::Window
        } else {
            classify_item(item)
        };

        out.push(CollectedItem {
            item_rc: item.clone(),
            parent_id,
            node_id,
            depth,
            abs_rect,
            local_w,
            local_h,
            ctx,
            kind,
        });

        let mut next_ctx = ctx;
        if let Some(op) = item.downcast::<Opacity>() {
            if op.as_pin_ref().opacity() <= 0.01 {
                next_ctx.hidden_by_opacity = true;
            }
        }
        if item.borrow().as_ref().clips_children() {
            next_ctx.clip = ctx
                .clip
                .intersect(abs_rect)
                .unwrap_or(RectF::new(0.0, 0.0, 0.0, 0.0));
        }
        if let Some(flick) = item.downcast::<Flickable>() {
            let cw = flick.as_pin_ref().content_width().get();
            let ch = flick.as_pin_ref().content_height().get();
            next_ctx.flickable_viewport = Some((abs_rect, cw, ch));
        }

        // Detect std-widgets ScrollView internal ScrollBar siblings alongside a Flickable child,
        // and detect modal/overlay roots via full-screen TouchArea backdrop.
        let mut sibling_flickable_rect: Option<RectF> = None;
        let is_fullscreen_node =
            depth >= 1 && abs_rect.w >= win_w * 0.90 && abs_rect.h >= win_h * 0.90;
        let is_floating_toast = depth == 1
            && ctx.flickable_viewport.is_none()
            && abs_rect.w >= 260.0
            && abs_rect.h >= 40.0
            && abs_rect.h <= 52.0
            && abs_rect.y >= win_h - 80.0
            && abs_rect.right() >= win_w - 32.0;
        let mut is_overlay_root = is_floating_toast
            || (is_fullscreen_node && item.downcast::<TouchArea>().is_some());
        let mut child_scan = item.first_child();
        while let Some(ch) = child_scan {
            if sibling_flickable_rect.is_none() && ch.downcast::<Flickable>().is_some() {
                let (f_rect, _, _) = item_abs_rect(&ch);
                sibling_flickable_rect = Some(f_rect);
            }
            if is_fullscreen_node && !is_overlay_root && ch.downcast::<TouchArea>().is_some() {
                let (t_rect, _, _) = item_abs_rect(&ch);
                if t_rect.w >= win_w * 0.90 && t_rect.h >= win_h * 0.90 {
                    is_overlay_root = true;
                }
            }
            child_scan = ch.next_sibling();
        }
        if is_overlay_root {
            *next_overlay_layer += 1;
            next_ctx.overlay_layer = *next_overlay_layer;
            if is_floating_toast {
                out[node_id].ctx.overlay_layer = *next_overlay_layer;
            }
        }

        let mut child = item.first_child();
        while let Some(ch) = child {
            let mut ch_ctx = next_ctx;
            if let Some(f_rect) = sibling_flickable_rect {
                if ch.downcast::<Flickable>().is_none() && is_std_scrollbar_child(&ch, f_rect) {
                    ch_ctx.in_std_scrollbar = true;
                }
            }
            walk(
                &ch,
                node_id,
                depth + 1,
                win_w,
                win_h,
                ch_ctx,
                next_overlay_layer,
                out,
            );
            child = ch.next_sibling();
        }
    }

    let root_ctx = AncestorCtx {
        clip: RectF::new(0.0, 0.0, win_w, win_h),
        flickable_viewport: None,
        hidden_by_opacity: false,
        in_std_scrollbar: false,
        overlay_layer: 0,
    };
    let mut next_overlay_layer = 0;
    walk(
        &root_rc,
        0,
        0,
        win_w,
        win_h,
        root_ctx,
        &mut next_overlay_layer,
        &mut out,
    );
    out
}

fn is_node_visible(node: &CollectedItem) -> bool {
    if node.ctx.hidden_by_opacity || node.ctx.in_std_scrollbar {
        return false;
    }
    if node.local_w <= 0.0 || node.local_h <= 0.0 {
        return false;
    }
    if !node.item_rc.is_visible() {
        return false;
    }
    node.abs_rect.intersect(node.ctx.clip).is_some()
}

fn is_ancestor_of(items: &[CollectedItem], maybe_anc_id: usize, mut cur_id: usize) -> bool {
    while cur_id != 0 {
        let p = items[cur_id].parent_id;
        if p == maybe_anc_id {
            return true;
        }
        cur_id = p;
    }
    maybe_anc_id == 0
}

fn is_intentional_elide_text(text: &str) -> bool {
    // Dynamic user/system-supplied strings explicitly marked with overflow: elide in SPEC.md §5.2
    let lower = text.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "autoexec.cfg"
            | "practice.cfg"
            | "comp_binds.cfg"
            | "comp_fps"
            | "autodetect"
            | "custom_optimization"
            | "energia da cpu (epp 0% em jogo)"
            | "ryzen 7 7800x3d · 32gb · rtx 4070"
            | "ryzen 7 7800x3d · 32gb · rtx 4070 ti super"
            | "v0.28.1 — 14.2 mb / 22.8 mb"
            | "-novid -high +fps_max 0 +exec autoexec.cfg"
            | "bind \"mouse4\" \"noclip\""
            | "sv_rethrow_last_grenade"
            | "give weapon_ak47"
            | "ativa cheats locais"
            | "spawn ak-47"
            | "repetir granada"
    )
}

fn verify_scene(
    root_tree: &ItemTreeRc,
    adapter: &Rc<dyn WindowAdapter>,
    pixels: &[Rgb8Pixel],
    meta: ScenarioMeta<'_>,
) {
    let win_w = meta.win_w as f32;
    let win_h = meta.win_h as f32;
    let items = collect_tree(root_tree, win_w, win_h);
    let mut violations: Vec<String> = Vec::new();

    // =========================================================================
    // SUITE 1: Alignment, Overlap & Bounds Containment
    // =========================================================================
    let mut top_bar_rect: Option<RectF> = None;
    let mut sidebar_rect: Option<RectF> = None;

    for node in &items {
        if node.depth == 0 || !is_node_visible(node) {
            continue;
        }

        // Ignore hidden-clip items or Clip wrappers with 0 size
        if node.item_rc.downcast::<Clip>().is_some() {
            continue;
        }

        // Detect TopBar & Sidebar geometrically when shell is active
        if meta.has_shell
            && matches!(
                node.kind,
                ItemKind::Rectangle | ItemKind::BasicBorderRectangle | ItemKind::BorderRectangle
            )
        {
            if top_bar_rect.is_none()
                && node.abs_rect.x <= 1.0
                && node.abs_rect.y <= 1.0
                && node.abs_rect.w >= win_w - 1.0
                && (node.abs_rect.h - 56.0).abs() <= 2.5
            {
                top_bar_rect = Some(node.abs_rect);
            }
            if sidebar_rect.is_none()
                && node.abs_rect.x <= 1.0
                && (node.abs_rect.y - 56.0).abs() <= 2.5
                && node.abs_rect.bottom() >= win_h - 2.5
                && node.abs_rect.w >= 60.0
                && node.abs_rect.w <= 240.0
            {
                sidebar_rect = Some(node.abs_rect);
            }
        }

        // Bounds containment check
        if let Some((vp, content_w, content_h)) = node.ctx.flickable_viewport {
            let is_horiz_scroll = content_w > vp.w + 1.0;
            let is_horiz_preset_strip = is_horiz_scroll && content_h <= 64.0;
            let is_scrollable_text_input =
                node.kind == ItemKind::TextInput && (is_horiz_scroll || vp.h <= 48.0);
            if !is_scrollable_text_input && !is_horiz_preset_strip {
                if node.abs_rect.x < vp.x - 0.5 || node.abs_rect.right() > vp.right() + 0.5 {
                    violations.push(format!(
                        "[{}] Suite 1 (Scroll Horizontal Overflow): item ({:.1}, {:.1}, {:.1}x{:.1}) excede viewport Flickable ({:.1}..{:.1})",
                        meta.name,
                        node.abs_rect.x,
                        node.abs_rect.y,
                        node.abs_rect.w,
                        node.abs_rect.h,
                        vp.x,
                        vp.right()
                    ));
                }
                if node.abs_rect.x < -0.5 || node.abs_rect.right() > win_w + 0.5 {
                    violations.push(format!(
                        "[{}] Suite 1 (Window Horizontal Bounds): item ({:.1}, {:.1}, {:.1}x{:.1}) excede largura {win_w}",
                        meta.name, node.abs_rect.x, node.abs_rect.y, node.abs_rect.w, node.abs_rect.h
                    ));
                }
            } else if is_horiz_preset_strip {
                if node.abs_rect.y < vp.y - 0.5 || node.abs_rect.bottom() > vp.bottom() + 0.5 {
                    violations.push(format!(
                        "[{}] Suite 1 (Horizontal Strip Vertical Bounds): item ({:.1}, {:.1}, {:.1}x{:.1}) excede viewport vertical ({:.1}..{:.1})",
                        meta.name,
                        node.abs_rect.x,
                        node.abs_rect.y,
                        node.abs_rect.w,
                        node.abs_rect.h,
                        vp.y,
                        vp.bottom()
                    ));
                }
            }
        } else {
            // Non-scrollable chrome, cards, headers, buttons, modal-cards
            if node.abs_rect.x < -0.5
                || node.abs_rect.y < -0.5
                || node.abs_rect.right() > win_w + 0.5
                || node.abs_rect.bottom() > win_h + 0.5
            {
                violations.push(format!(
                    "[{}] Suite 1 (Window Bounds): item não-rolável ({:.1}, {:.1}, {:.1}x{:.1}) fora de [0..{win_w}, 0..{win_h}]",
                    meta.name, node.abs_rect.x, node.abs_rect.y, node.abs_rect.w, node.abs_rect.h
                ));
            }
        }
    }

    if meta.has_shell {
        match top_bar_rect {
            None => violations.push(format!(
                "[{}] Suite 1/4: TopBar [0, 0 .. {win_w}, 56] não encontrada",
                meta.name
            )),
            Some(tb) => {
                if tb.x.abs() > 1.0 || tb.y.abs() > 1.0 || (tb.w - win_w).abs() > 1.5 {
                    violations.push(format!(
                        "[{}] Suite 1: TopBar geometria inesperada ({:.1}, {:.1}, {:.1}x{:.1})",
                        meta.name, tb.x, tb.y, tb.w, tb.h
                    ));
                }
                if (tb.h - 56.0).abs() > 2.0 {
                    violations.push(format!(
                        "[{}] Suite 4: TopBar.height = {:.1}px (esperado 56px ±2px)",
                        meta.name, tb.h
                    ));
                }
            }
        }

        match sidebar_rect {
            None => violations.push(format!(
                "[{}] Suite 1/4: Sidebar em x=0, y=56 não encontrada",
                meta.name
            )),
            Some(sb) => {
                if sb.x.abs() > 1.0 || (sb.y - 56.0).abs() > 2.0 {
                    violations.push(format!(
                        "[{}] Suite 1: Sidebar origem inesperada ({:.1}, {:.1}) — esperado (0, 56)",
                        meta.name, sb.x, sb.y
                    ));
                }
                if meta.win_w > 1120 {
                    if sb.w < 216.0 || sb.w > 224.0 {
                        violations.push(format!(
                            "[{}] Suite 4: Sidebar.width expandida = {:.1}px (esperado [216, 224])",
                            meta.name, sb.w
                        ));
                    }
                } else if sb.w < 64.0 || sb.w > 80.0 {
                    violations.push(format!(
                        "[{}] Suite 4: Sidebar.width compacta = {:.1}px (esperado [64, 80])",
                        meta.name, sb.w
                    ));
                }
                if let Some(tb) = top_bar_rect {
                    if sb.y < tb.bottom() - 0.5 {
                        violations.push(format!(
                            "[{}] Suite 1: Sidebar (y={:.1}) sobrepõe TopBar (bottom={:.1})",
                            meta.name,
                            sb.y,
                            tb.bottom()
                        ));
                    }
                }
            }
        }

        // Verify workspace items (excluding full-screen backdrops/floating overlays) don't overlap TopBar/Sidebar
        if !meta.has_modal_or_overlay {
            if let (Some(tb), Some(sb)) = (top_bar_rect, sidebar_rect) {
                for node in &items {
                    if !is_node_visible(node) {
                        continue;
                    }
                    if matches!(node.kind, ItemKind::ComplexText | ItemKind::SimpleText) {
                        let r = node.abs_rect;
                        let in_topbar = r.bottom() <= tb.bottom() + 0.5 && r.y >= -0.5;
                        let in_sidebar = r.right() <= sb.right() + 0.5 && r.y >= tb.bottom() - 0.5;
                        let in_workspace = r.x >= sb.right() - 0.5 && r.y >= tb.bottom() - 0.5;
                        if !in_topbar && !in_sidebar && !in_workspace {
                            violations.push(format!(
                                "[{}] Suite 1 (Regiões): texto ({:.1}, {:.1}, {:.1}x{:.1}) cruza fronteira entre TopBar/Sidebar/Workspace",
                                meta.name, r.x, r.y, r.w, r.h
                            ));
                        }
                    }
                }
            }
        }
    }

    // Sibling / Interactive TouchArea non-overlap & alignment check (per overlay layer; only full-screen modal backdrops >=90% are excluded)
    {
        let touch_nodes: Vec<&CollectedItem> = items
            .iter()
            .filter(|n| {
                is_node_visible(n)
                    && n.kind == ItemKind::TouchArea
                    && n.item_rc
                        .downcast::<TouchArea>()
                        .is_some_and(|t| t.as_pin_ref().enabled())
                    && !(n.abs_rect.w >= win_w * 0.90 && n.abs_rect.h >= win_h * 0.90)
            })
            .collect();

        for i in 0..touch_nodes.len() {
            for j in (i + 1)..touch_nodes.len() {
                let a = touch_nodes[i];
                let b = touch_nodes[j];
                if a.ctx.overlay_layer != b.ctx.overlay_layer {
                    continue;
                }
                let (Some(a_hit), Some(b_hit)) = (
                    a.abs_rect.intersect(a.ctx.clip),
                    b.abs_rect.intersect(b.ctx.clip),
                ) else {
                    continue;
                };
                if let Some(inter) = a_hit.intersect(b_hit) {
                    if inter.w > 1.0 && inter.h > 1.0 {
                        // Allow parent-wrapper TouchArea (e.g., PresetButton/TweakSwitch/BindCommandCard card TouchArea covering >=85% of parent container of nested control TouchArea)
                        let a_parent = &items[a.parent_id];
                        let b_parent = &items[b.parent_id];
                        let a_wraps_b = is_ancestor_of(&items, a.parent_id, b.node_id)
                            && a.abs_rect.area() >= a_parent.abs_rect.area() * 0.85;
                        let b_wraps_a = is_ancestor_of(&items, b.parent_id, a.node_id)
                            && b.abs_rect.area() >= b_parent.abs_rect.area() * 0.85;
                        if !a_wraps_b && !b_wraps_a {
                            violations.push(format!(
                                "[{}] Suite 1 (TouchArea Overlap): TouchAreas ({:.1},{:.1},{:.1}x{:.1}) e ({:.1},{:.1},{:.1}x{:.1}) sobrepõem ({:.1}x{:.1})",
                                meta.name,
                                a.abs_rect.x,
                                a.abs_rect.y,
                                a.abs_rect.w,
                                a.abs_rect.h,
                                b.abs_rect.x,
                                b.abs_rect.y,
                                b.abs_rect.w,
                                b.abs_rect.h,
                                inter.w,
                                inter.h
                            ));
                        }
                    }
                }
            }
        }
    }

    // Sibling horizontal row & vertical column alignment on direct same-parent visible boxes
    let mut by_parent: std::collections::HashMap<usize, Vec<&CollectedItem>> =
        std::collections::HashMap::new();
    for node in &items {
        if node.depth > 0
            && is_node_visible(node)
            && matches!(
                node.kind,
                ItemKind::Rectangle | ItemKind::BasicBorderRectangle | ItemKind::BorderRectangle
            )
            && node.abs_rect.w >= 24.0
            && node.abs_rect.h >= 20.0
            && !(node.abs_rect.w >= win_w * 0.90 && node.abs_rect.h >= win_h * 0.90)
        {
            by_parent.entry(node.parent_id).or_default().push(node);
        }
    }
    for siblings in by_parent.values() {
        if siblings.len() < 2 {
            continue;
        }
        for i in 0..siblings.len() {
            for j in (i + 1)..siblings.len() {
                let a = siblings[i].abs_rect;
                let b = siblings[j].abs_rect;
                // Same horizontal band (row of cards/buttons): check center-y alignment <= 4px & no overlap
                if (a.cy() - b.cy()).abs() <= 4.0 {
                    if let Some(inter) = a.intersect(b) {
                        if inter.w > 1.5 && inter.h > 1.5 {
                            violations.push(format!(
                                "[{}] Suite 1 (Row Overlap): irmãos alinhados na mesma linha ({:.1},{:.1},{:.1}x{:.1}) e ({:.1},{:.1},{:.1}x{:.1}) sobrepõem",
                                meta.name, a.x, a.y, a.w, a.h, b.x, b.y, b.w, b.h
                            ));
                        }
                    }
                }
                // Same vertical column: check zero vertical overlap
                if (a.x - b.x).abs() <= 2.0 && (a.w - b.w).abs() <= 4.0 {
                    if let Some(inter) = a.intersect(b) {
                        if inter.w > 2.0 && inter.h > 1.5 {
                            violations.push(format!(
                                "[{}] Suite 1 (Column Overlap): irmãos na mesma coluna ({:.1},{:.1},{:.1}x{:.1}) e ({:.1},{:.1},{:.1}x{:.1}) sobrepõem",
                                meta.name, a.x, a.y, a.w, a.h, b.x, b.y, b.w, b.h
                            ));
                        }
                    }
                }
            }
        }
    }

    // =========================================================================
    // SUITE 2: Zero Clipped or Overflowing Text
    // =========================================================================
    for node in &items {
        if !is_node_visible(node) {
            continue;
        }
        // Skip text completely clipped horizontally or outside window
        if node.abs_rect.right() < 0.0 || node.abs_rect.x > win_w {
            continue;
        }

        if let Some(ct) = node.item_rc.downcast::<ComplexText>() {
            let ct_ref = ct.as_pin_ref();
            let txt = ct_ref.text();
            if txt.trim().is_empty() {
                continue;
            }
            let wrap = ct_ref.wrap();
            let overflow = ct_ref.overflow();
            let item_pin = node.item_rc.borrow();
            let horiz = item_pin.as_ref().layout_info(
                Orientation::Horizontal,
                -1.0,
                adapter,
                &node.item_rc,
            );
            let vert = item_pin.as_ref().layout_info(
                Orientation::Vertical,
                node.local_w,
                adapter,
                &node.item_rc,
            );

            match wrap {
                TextWrap::NoWrap => {
                    let allow_elide =
                        overflow == TextOverflow::Elide && is_intentional_elide_text(txt.as_str());
                    if !allow_elide && horiz.preferred > node.local_w + 1.0 {
                        violations.push(format!(
                            "[{}] Suite 2 (Text Horizontal Clip/Overflow): {:?} \"{}\": horiz.preferred={:.1} > width={:.1} (pos=({:.1},{:.1}))",
                            meta.name,
                            overflow,
                            txt.as_str(),
                            horiz.preferred,
                            node.local_w,
                            node.abs_rect.x,
                            node.abs_rect.y
                        ));
                    }
                    if vert.preferred > node.local_h + 1.0 {
                        violations.push(format!(
                            "[{}] Suite 2 (Text Vertical Clip): \"{}\": vert.preferred={:.1} > height={:.1} (pos=({:.1},{:.1}))",
                            meta.name,
                            txt.as_str(),
                            vert.preferred,
                            node.local_h,
                            node.abs_rect.x,
                            node.abs_rect.y
                        ));
                    }
                }
                TextWrap::WordWrap | TextWrap::CharWrap | _ => {
                    if horiz.min > node.local_w + 1.0 {
                        violations.push(format!(
                            "[{}] Suite 2 (Wrapped Text Min Width): \"{}\": horiz.min={:.1} > width={:.1} (pos=({:.1},{:.1}))",
                            meta.name,
                            txt.as_str(),
                            horiz.min,
                            node.local_w,
                            node.abs_rect.x,
                            node.abs_rect.y
                        ));
                    }
                    if vert.preferred > node.local_h + 1.0 {
                        violations.push(format!(
                            "[{}] Suite 2 (Wrapped Text Vertical Clip): \"{}\": vert.preferred={:.1} > height={:.1} (width={:.1}, pos=({:.1},{:.1}))",
                            meta.name,
                            txt.as_str(),
                            vert.preferred,
                            node.local_h,
                            node.local_w,
                            node.abs_rect.x,
                            node.abs_rect.y
                        ));
                    }
                }
            }
        } else if let Some(st) = node.item_rc.downcast::<SimpleText>() {
            let txt = st.as_pin_ref().text();
            if txt.trim().is_empty() {
                continue;
            }
            let item_pin = node.item_rc.borrow();
            let horiz = item_pin.as_ref().layout_info(
                Orientation::Horizontal,
                -1.0,
                adapter,
                &node.item_rc,
            );
            let vert = item_pin.as_ref().layout_info(
                Orientation::Vertical,
                node.local_w,
                adapter,
                &node.item_rc,
            );
            if horiz.preferred > node.local_w + 1.0 {
                violations.push(format!(
                    "[{}] Suite 2 (SimpleText Horizontal Overflow): \"{}\": horiz.preferred={:.1} > width={:.1} (pos=({:.1},{:.1}))",
                    meta.name,
                    txt.as_str(),
                    horiz.preferred,
                    node.local_w,
                    node.abs_rect.x,
                    node.abs_rect.y
                ));
            }
            if vert.preferred > node.local_h + 1.0 {
                violations.push(format!(
                    "[{}] Suite 2 (SimpleText Vertical Clip): \"{}\": vert.preferred={:.1} > height={:.1} (pos=({:.1},{:.1}))",
                    meta.name,
                    txt.as_str(),
                    vert.preferred,
                    node.local_h,
                    node.abs_rect.x,
                    node.abs_rect.y
                ));
            }
        }
    }

    // =========================================================================
    // SUITE 3: Color Token Compliance (ItemTree Brushes + Software Pixel Audit)
    // =========================================================================
    for node in &items {
        if !is_node_visible(node) {
            continue;
        }
        if let Some(rect_item) = node.item_rc.downcast::<Rectangle>() {
            check_brush_tokens(
                &rect_item.as_pin_ref().background(),
                "Rectangle.background",
                node.abs_rect,
                meta.allow_crosshair_swatches,
                meta.name,
                &mut violations,
            );
        } else if let Some(bbr) = node.item_rc.downcast::<BasicBorderRectangle>() {
            let r = bbr.as_pin_ref();
            check_brush_tokens(
                &r.background(),
                "BasicBorderRectangle.background",
                node.abs_rect,
                meta.allow_crosshair_swatches,
                meta.name,
                &mut violations,
            );
            if r.border_width().get() > 0.0 {
                check_brush_tokens(
                    &r.border_color(),
                    "BasicBorderRectangle.border_color",
                    node.abs_rect,
                    meta.allow_crosshair_swatches,
                    meta.name,
                    &mut violations,
                );
            }
        } else if let Some(br) = node.item_rc.downcast::<BorderRectangle>() {
            let r = br.as_pin_ref();
            check_brush_tokens(
                &r.background(),
                "BorderRectangle.background",
                node.abs_rect,
                meta.allow_crosshair_swatches,
                meta.name,
                &mut violations,
            );
            if r.border_width().get() > 0.0 {
                check_brush_tokens(
                    &r.border_color(),
                    "BorderRectangle.border_color",
                    node.abs_rect,
                    meta.allow_crosshair_swatches,
                    meta.name,
                    &mut violations,
                );
            }
        } else if let Some(ct) = node.item_rc.downcast::<ComplexText>() {
            check_brush_tokens(
                &ct.as_pin_ref().color(),
                "ComplexText.color",
                node.abs_rect,
                false,
                meta.name,
                &mut violations,
            );
        } else if let Some(st) = node.item_rc.downcast::<SimpleText>() {
            check_brush_tokens(
                &st.as_pin_ref().color(),
                "SimpleText.color",
                node.abs_rect,
                false,
                meta.name,
                &mut violations,
            );
        } else if let Some(p) = node.item_rc.downcast::<SlintPath>() {
            let pr = p.as_pin_ref();
            check_brush_tokens(
                &pr.fill(),
                "Path.fill",
                node.abs_rect,
                meta.allow_crosshair_swatches,
                meta.name,
                &mut violations,
            );
            if pr.stroke_width().get() > 0.0 {
                check_brush_tokens(
                    &pr.stroke(),
                    "Path.stroke",
                    node.abs_rect,
                    meta.allow_crosshair_swatches,
                    meta.name,
                    &mut violations,
                );
            }
        }
    }

    // Software-rendered pixel audit
    let mut found_canvas = false;
    let mut found_sidebar = false;
    let mut found_surface = false;
    let mut found_border = false;
    let mut found_accent = false;

    for (idx, px) in pixels.iter().enumerate() {
        let rgb = (px.r, px.g, px.b);
        if rgb == (0x08, 0x0D, 0x14) {
            found_canvas = true;
        } else if rgb == (0x0B, 0x12, 0x1C) {
            found_sidebar = true;
        } else if rgb == (0x11, 0x1B, 0x28) {
            found_surface = true;
        } else if rgb == (0x26, 0x35, 0x48) {
            found_border = true;
        } else if rgb == (0xB7, 0xF5, 0x2A) {
            found_accent = true;
        }

        if !meta.allow_crosshair_swatches {
            for &(lr, lg, lb, label) in &LEGACY_FORBIDDEN_RGB {
                if rgb == (lr, lg, lb) {
                    let x = idx % meta.win_w as usize;
                    let y = idx / meta.win_w as usize;
                    violations.push(format!(
                        "[{}] Suite 3 (Pixel Legacy Hex): pixel legado {label} detectado em ({x}, {y})",
                        meta.name
                    ));
                    break;
                }
            }
        }
    }

    if !meta.has_modal_or_overlay && meta.has_shell {
        if !found_canvas {
            violations.push(format!(
                "[{}] Suite 3 (Pixel Presence): bg.canvas #080D14 ausente no frame",
                meta.name
            ));
        }
        if !found_sidebar {
            violations.push(format!(
                "[{}] Suite 3 (Pixel Presence): bg.sidebar #0B121C ausente no frame",
                meta.name
            ));
        }
        if !found_surface {
            violations.push(format!(
                "[{}] Suite 3 (Pixel Presence): bg.surface #111B28 ausente no frame",
                meta.name
            ));
        }
        if !found_border {
            violations.push(format!(
                "[{}] Suite 3 (Pixel Presence): border.subtle #263548 ausente no frame",
                meta.name
            ));
        }
        if meta.expect_accent_cta_pixels && !found_accent {
            violations.push(format!(
                "[{}] Suite 3 (Pixel Presence): accent.primary #B7F52A ausente no frame",
                meta.name
            ));
        }
    } else if !meta.has_shell && (!found_canvas || !found_surface) {
        violations.push(format!(
            "[{}] Suite 3 (Pixel Presence): tokens base (#080D14/#111B28) ausentes na sub-view",
            meta.name
        ));
    }

    // =========================================================================
    // SUITE 4: Component Dimensions & Responsive Rules
    // =========================================================================
    let mut has_direct_touch_area = vec![false; items.len()];
    let mut has_descendant_text = vec![false; items.len()];
    let mut descendant_text_count = vec![0usize; items.len()];
    let mut has_descendant_path = vec![false; items.len()];
    let mut has_descendant_text_input = vec![false; items.len()];
    for node in &items {
        if node.depth == 0 {
            continue;
        }
        if node.kind == ItemKind::Path
            && !node.ctx.hidden_by_opacity
            && !node.ctx.in_std_scrollbar
            && node.local_w > 0.0
            && node.local_h > 0.0
        {
            let mut cur = node.parent_id;
            while cur != 0 {
                has_descendant_path[cur] = true;
                cur = items[cur].parent_id;
            }
        }
        if !is_node_visible(node) {
            continue;
        }
        if node.kind == ItemKind::TouchArea
            && node
                .item_rc
                .downcast::<TouchArea>()
                .is_some_and(|t| t.as_pin_ref().enabled())
        {
            has_direct_touch_area[node.parent_id] = true;
        }
        if matches!(node.kind, ItemKind::ComplexText | ItemKind::SimpleText) {
            let mut cur = node.parent_id;
            while cur != 0 {
                has_descendant_text[cur] = true;
                descendant_text_count[cur] += 1;
                cur = items[cur].parent_id;
            }
        }
        if node.kind == ItemKind::TextInput {
            let mut cur = node.parent_id;
            while cur != 0 {
                has_descendant_text_input[cur] = true;
                cur = items[cur].parent_id;
            }
        }
    }

    for node in &items {
        if node.depth == 0 || !is_node_visible(node) {
            continue;
        }

        // Action button height check [36, 42]px across all views and modals (excluding TopBar pills when TopBar is present, compact tertiary pills < 110px wide, StyleChip 44px selection tiles, 32px DisclosureToggles, and 32px BindsView category filter tabs)
        let min_btn_y = top_bar_rect.map_or(0.0, |tb| tb.bottom());
        if matches!(
            node.kind,
            ItemKind::Rectangle | ItemKind::BasicBorderRectangle | ItemKind::BorderRectangle
        ) && has_direct_touch_area[node.node_id]
            && has_descendant_text[node.node_id]
            && node.abs_rect.y >= min_btn_y
            && node.abs_rect.w >= 110.0
            && node.abs_rect.w <= 420.0
            && node.abs_rect.h >= 26.0
            && node.abs_rect.h <= 46.0
        {
            let parent = &items[node.parent_id];
            let is_compact_switcher_pill = node.abs_rect.h >= 27.5
                && node.abs_rect.h <= 29.0
                && parent.abs_rect.h <= 38.0;
            let is_style_tile_card = descendant_text_count[node.node_id] >= 2
                && (node.abs_rect.h - 44.0).abs() <= 1.5;
            let is_disclosure_toggle = (node.abs_rect.h - 32.0).abs() <= 0.5
                && has_descendant_path[node.node_id]
                && node.abs_rect.w <= 140.0;
            let is_binds_category_tab = meta.name.contains("binds_")
                && (node.abs_rect.h - 32.0).abs() <= 0.5
                && node.abs_rect.y >= 170.0
                && node.abs_rect.y <= 225.0
                && node.abs_rect.w <= 160.0;
            if !is_compact_switcher_pill
                && !is_style_tile_card
                && !is_disclosure_toggle
                && !is_binds_category_tab
                && (node.abs_rect.h < 35.5 || node.abs_rect.h > 42.5)
            {
                violations.push(format!(
                    "[{}] Suite 4 (Button Height): botão ({:.1}x{:.1}) fora de [36, 42]px em ({:.1},{:.1})",
                    meta.name, node.abs_rect.w, node.abs_rect.h, node.abs_rect.x, node.abs_rect.y
                ));
            }
        }

        // Card radius & 1px border check on visible bordered cards (w >= 180, h >= 80, excluding full-screen backdrop)
        if let Some(bbr) = node.item_rc.downcast::<BasicBorderRectangle>() {
            let r = bbr.as_pin_ref();
            let bw = r.border_width().get();
            let br = r.border_radius().get();
            let is_fullscreen = node.abs_rect.w >= win_w - 2.0 && node.abs_rect.h >= win_h - 2.0;

            if !is_fullscreen && bw > 0.0 {
                let is_circle = (node.abs_rect.w - node.abs_rect.h).abs() <= 1.0
                    && (br - node.abs_rect.w * 0.5).abs() <= 1.0;
                let is_slider_thumb =
                    is_circle && node.abs_rect.w <= 18.0 && node.abs_rect.h <= 18.0;
                if !is_slider_thumb && (bw - 1.0).abs() > 0.6 {
                    violations.push(format!(
                        "[{}] Suite 4 (Border Width): BasicBorderRectangle com border-width={:.1}px (esperado 1px) em ({:.1},{:.1},{:.1}x{:.1})",
                        meta.name, bw, node.abs_rect.x, node.abs_rect.y, node.abs_rect.w, node.abs_rect.h
                    ));
                }
                if node.abs_rect.w >= 200.0 && node.abs_rect.h >= 90.0 && br > 0.0 && (br - 12.0).abs() > 0.5 {
                    violations.push(format!(
                        "[{}] Suite 4 (Card Radius): card ({:.1}x{:.1}) com border-radius={:.1}px (esperado 12px)",
                        meta.name, node.abs_rect.w, node.abs_rect.h, br
                    ));
                }
                let is_interactive_control = has_direct_touch_area[node.node_id]
                    || has_descendant_text_input[node.node_id];
                if !is_circle
                    && is_interactive_control
                    && node.abs_rect.h >= 26.0
                    && node.abs_rect.h <= 44.0
                    && node.abs_rect.w >= 32.0
                    && br > 0.0
                    && (br < 7.0 || br > 9.0)
                {
                    violations.push(format!(
                        "[{}] Suite 4 (Control Radius): controle ({:.1}x{:.1}) com border-radius={:.1}px (esperado [7, 9]px)",
                        meta.name, node.abs_rect.w, node.abs_rect.h, br
                    ));
                }
            }
        }

        // Interactive TouchArea minimum target size >= 32px for primary/secondary controls & buttons
        if node.kind == ItemKind::TouchArea {
            let ta_enabled = node
                .item_rc
                .downcast::<TouchArea>()
                .is_some_and(|t| t.as_pin_ref().enabled());
            if ta_enabled {
                let parent = &items[node.parent_id];
                let is_tiny_input_clear = node.abs_rect.w <= 24.5 && node.abs_rect.h <= 24.5;
                let is_compact_switcher_pill = node.abs_rect.h >= 27.5
                    && node.abs_rect.h <= 29.0
                    && parent.abs_rect.h <= 30.0
                    && node.abs_rect.w >= 48.0;
                if !is_tiny_input_clear
                    && !is_compact_switcher_pill
                    && (node.abs_rect.w < 31.5 || node.abs_rect.h < 31.5)
                {
                    violations.push(format!(
                        "[{}] Suite 4 (Touch Target): TouchArea interativo ({:.1}x{:.1}) menor que 32px em ({:.1},{:.1})",
                        meta.name, node.abs_rect.w, node.abs_rect.h, node.abs_rect.x, node.abs_rect.y
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Falhas de verificação de layout em [{}]:\n  - {}",
        meta.name,
        violations.join("\n  - ")
    );
}

fn sample_presets() -> ModelRc<PresetModel> {
    ModelRc::new(VecModel::from(vec![
        PresetModel {
            name: "AutoDetect".into(),
            tag: "auto".into(),
        },
        PresetModel {
            name: "Comp_FPS".into(),
            tag: "user".into(),
        },
    ]))
}

fn sample_cfg_files() -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(vec![
        SharedString::from("autoexec.cfg"),
        SharedString::from("practice.cfg"),
        SharedString::from("comp_binds.cfg"),
    ]))
}

fn populate_sample_binds_state(ui: &MainWindow, grid_mode: bool) {
    let binds = ui.global::<BindsState>();
    binds.set_is_grid_view(grid_mode);
    binds.set_existing_cfg_files(sample_cfg_files());
    binds.set_selected_existing_file("autoexec.cfg".into());
    binds.set_file_name_input("autoexec.cfg".into());
    binds.set_bound_key("MOUSE4".into());
    binds.set_bind_preview_line("bind \"MOUSE4\" \"noclip\"".into());
    binds.set_selected_commands_count(2);
    binds.set_filtered_commands_count(4);

    let empty_cell = BindGridCell {
        present: false,
        command_index: -1,
        title: "".into(),
        info: "".into(),
        description: "".into(),
        command_value: "".into(),
        checked: false,
        featured: false,
    };

    let rows = if grid_mode {
        vec![
            BindCatalogRow {
                row_kind: 0,
                command_index: -1,
                title: "2. Treinamento".into(),
                subtitle: "Exigem sv_cheats 1".into(),
                command_value: "".into(),
                checked: false,
                featured: false,
                cell_0: empty_cell.clone(),
                cell_1: empty_cell.clone(),
                cell_2: empty_cell.clone(),
                cell_3: empty_cell.clone(),
            },
            BindCatalogRow {
                row_kind: 3,
                command_index: -1,
                title: "".into(),
                subtitle: "".into(),
                command_value: "".into(),
                checked: false,
                featured: false,
                cell_0: BindGridCell {
                    present: true,
                    command_index: 16,
                    title: "sv_cheats 1".into(),
                    info: "Ativa cheats locais".into(),
                    description: "Ativa comandos de treino no servidor local.".into(),
                    command_value: "sv_cheats 1".into(),
                    checked: true,
                    featured: true,
                },
                cell_1: BindGridCell {
                    present: true,
                    command_index: 17,
                    title: "noclip".into(),
                    info: "Voo livre".into(),
                    description: "Atravessa paredes e objetos no mapa.".into(),
                    command_value: "noclip".into(),
                    checked: true,
                    featured: false,
                },
                cell_2: BindGridCell {
                    present: true,
                    command_index: 18,
                    title: "give weapon_ak47".into(),
                    info: "Spawn AK-47".into(),
                    description: "Entrega uma AK-47 ao jogador.".into(),
                    command_value: "give weapon_ak47".into(),
                    checked: false,
                    featured: false,
                },
                cell_3: BindGridCell {
                    present: true,
                    command_index: 19,
                    title: "sv_rethrow_last_grenade".into(),
                    info: "Repetir granada".into(),
                    description: "Relança a última granada arremessada.".into(),
                    command_value: "sv_rethrow_last_grenade".into(),
                    checked: false,
                    featured: false,
                },
            },
        ]
    } else {
        vec![
            BindCatalogRow {
                row_kind: 0,
                command_index: -1,
                title: "2. Treinamento".into(),
                subtitle: "Exigem sv_cheats 1".into(),
                command_value: "".into(),
                checked: false,
                featured: false,
                cell_0: empty_cell.clone(),
                cell_1: empty_cell.clone(),
                cell_2: empty_cell.clone(),
                cell_3: empty_cell.clone(),
            },
            BindCatalogRow {
                row_kind: 1,
                command_index: -1,
                title: "Pré-requisito de Treino (sv_cheats)".into(),
                subtitle: "Obrigatório ativar (1) antes de usar comandos de treino".into(),
                command_value: "ESSENCIAL".into(),
                checked: false,
                featured: true,
                cell_0: empty_cell.clone(),
                cell_1: empty_cell.clone(),
                cell_2: empty_cell.clone(),
                cell_3: empty_cell.clone(),
            },
            BindCatalogRow {
                row_kind: 2,
                command_index: 16,
                title: "sv_cheats 1".into(),
                subtitle: "Ativa os cheats no servidor local (1) para treino.".into(),
                command_value: "sv_cheats 1".into(),
                checked: true,
                featured: true,
                cell_0: empty_cell.clone(),
                cell_1: empty_cell.clone(),
                cell_2: empty_cell.clone(),
                cell_3: empty_cell.clone(),
            },
            BindCatalogRow {
                row_kind: 2,
                command_index: 17,
                title: "noclip".into(),
                subtitle: "Liga/desliga o voo livre atravessando paredes e objetos.".into(),
                command_value: "noclip".into(),
                checked: true,
                featured: false,
                cell_0: empty_cell.clone(),
                cell_1: empty_cell.clone(),
                cell_2: empty_cell.clone(),
                cell_3: empty_cell,
            },
        ]
    };

    binds.set_catalog_rows(ModelRc::new(VecModel::from(rows)));
}

fn rgb_from_brush(brush: &Brush) -> Option<(u8, u8, u8)> {
    if brush.is_transparent() {
        return None;
    }
    let c = brush.color();
    if c.alpha() == 0 {
        return None;
    }
    Some((c.red(), c.green(), c.blue()))
}

fn verify_hover_contrast_for_action_buttons(
    root_tree: &ItemTreeRc,
    window: &Rc<MinimalSoftwareWindow>,
    w: u32,
    h: u32,
    scenario_name: &str,
) {
    let win_w = w as f32;
    let win_h = h as f32;
    let items = collect_tree(root_tree, win_w, win_h);

    let mut has_direct_touch = vec![false; items.len()];
    let mut has_desc_text = vec![false; items.len()];
    for node in &items {
        if node.depth == 0 || !is_node_visible(node) {
            continue;
        }
        if node.kind == ItemKind::TouchArea
            && node
                .item_rc
                .downcast::<TouchArea>()
                .is_some_and(|t| t.as_pin_ref().enabled())
        {
            has_direct_touch[node.parent_id] = true;
        }
        if matches!(node.kind, ItemKind::ComplexText | ItemKind::SimpleText) {
            let mut cur = node.parent_id;
            while cur != 0 {
                has_desc_text[cur] = true;
                cur = items[cur].parent_id;
            }
        }
    }

    let button_rects: Vec<RectF> = items
        .iter()
        .filter(|n| {
            n.depth > 0
                && is_node_visible(n)
                && matches!(
                    n.kind,
                    ItemKind::Rectangle | ItemKind::BasicBorderRectangle | ItemKind::BorderRectangle
                )
                && has_direct_touch[n.node_id]
                && has_desc_text[n.node_id]
                && n.abs_rect.y < 140.0
                && n.abs_rect.h >= 34.0
                && n.abs_rect.h <= 44.0
                && n.abs_rect.w >= 70.0
                && n.abs_rect.w <= 220.0
        })
        .map(|n| n.abs_rect)
        .collect();

    let mut violations = Vec::new();
    for btn in button_rects {
        let cx = btn.x + btn.w * 0.5;
        let cy = btn.y + btn.h * 0.5;
        window.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(cx, cy),
        });
        std::thread::sleep(std::time::Duration::from_millis(120));
        let _ = render_at(window, w, h);

        let hovered_items = collect_tree(root_tree, win_w, win_h);
        let btn_node = hovered_items.iter().find(|n| {
            is_node_visible(n)
                && matches!(
                    n.kind,
                    ItemKind::Rectangle | ItemKind::BasicBorderRectangle | ItemKind::BorderRectangle
                )
                && (n.abs_rect.x - btn.x).abs() <= 1.0
                && (n.abs_rect.y - btn.y).abs() <= 1.0
                && (n.abs_rect.w - btn.w).abs() <= 1.0
                && (n.abs_rect.h - btn.h).abs() <= 1.0
        });

        let Some(btn_node) = btn_node else {
            continue;
        };
        let bg_rgb = if let Some(r) = btn_node.item_rc.downcast::<Rectangle>() {
            rgb_from_brush(&r.as_pin_ref().background())
        } else if let Some(r) = btn_node.item_rc.downcast::<BasicBorderRectangle>() {
            rgb_from_brush(&r.as_pin_ref().background())
        } else if let Some(r) = btn_node.item_rc.downcast::<BorderRectangle>() {
            rgb_from_brush(&r.as_pin_ref().background())
        } else {
            None
        };
        let Some((br, bg, bb)) = bg_rgb else {
            continue;
        };

        for tn in hovered_items.iter().filter(|n| {
            is_node_visible(n)
                && matches!(n.kind, ItemKind::ComplexText | ItemKind::SimpleText)
                && is_ancestor_of(&hovered_items, btn_node.node_id, n.node_id)
        }) {
            let (txt, fg_brush) = if let Some(ct) = tn.item_rc.downcast::<ComplexText>() {
                (ct.as_pin_ref().text(), ct.as_pin_ref().color())
            } else if let Some(st) = tn.item_rc.downcast::<SimpleText>() {
                (st.as_pin_ref().text(), st.as_pin_ref().color())
            } else {
                continue;
            };
            if let Some((fr, fg, fb)) = rgb_from_brush(&fg_brush) {
                let dr = (fr as i32 - br as i32).abs();
                let dg = (fg as i32 - bg as i32).abs();
                let db = (fb as i32 - bb as i32).abs();
                if (fr, fg, fb) == (br, bg, bb) || (dr + dg + db) < 80 {
                    violations.push(format!(
                        "[{scenario_name}] Hover Contrast: botão \"{}\" com texto #{fr:02X}{fg:02X}{fb:02X} ilegível sobre fundo #{br:02X}{bg:02X}{bb:02X} em ({:.1},{:.1})",
                        txt.as_str(),
                        btn.x,
                        btn.y
                    ));
                }
            }
        }
    }

    window.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(-10.0, -10.0),
    });

    assert!(
        violations.is_empty(),
        "Falhas de contraste em hover [{scenario_name}]:\n  - {}",
        violations.join("\n  - ")
    );
}

fn run_main_window_matrix_for_locale(
    window: &Rc<MinimalSoftwareWindow>,
    locale: &str,
    failures: &mut Vec<String>,
) {
    let adapter: Rc<dyn WindowAdapter> = window.clone();
    slint::select_bundled_translation(locale)
        .unwrap_or_else(|e| panic!("Falha ao selecionar tradução '{locale}': {e:?}"));

    let sizes: [(u32, u32); 4] = [(1440, 900), (1250, 760), (1121, 700), (1100, 700)];

    macro_rules! check_scene {
        ($ui:expr, $w:expr, $h:expr, $meta:expr) => {{
            let pixels = render_at(window, $w, $h);
            let tree = WindowInner::from_pub($ui.window()).component();
            if let Err(err) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                verify_scene(&tree, &adapter, &pixels, $meta);
            })) {
                if let Some(msg) = err.downcast_ref::<String>() {
                    failures.push(msg.clone());
                } else if let Some(msg) = err.downcast_ref::<&str>() {
                    failures.push((*msg).to_string());
                } else {
                    failures.push(format!("Panic desconhecido em {}", $meta.name));
                }
            }
        }};
    }

    for &(w, h) in &sizes {
        // 1. Tab 0 (Painel) — Sem perfil
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_active_tab(0);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/tab0_no_profile"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        // 2. Tab 0 (Painel) — Perfil ativo + banners + hardware + CS2 rodando
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_active_tab(0);
            ui.set_presets(sample_presets());
            ui.set_active_preset("Comp_FPS".into());
            ui.set_cs2_process_running(true);
            ui.set_hardware_summary("Ryzen 7 7800X3D · 32GB · RTX 4070 Ti SUPER".into());
            ui.set_cpu_tweak_active(true);
            ui.set_cpu_tweak_applied(true);
            ui.set_timer_tweak_active(true);
            ui.set_timer_tweak_applied(false);
            ui.set_update_state(2);
            ui.set_update_available_version("0.28.1".into());
            ui.set_show_dashboard_update_banner(true);
            ui.set_has_new_optimization_available(true);
            ui.set_new_optimization_names("Energia da CPU (EPP 0% em Jogo)".into());
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/tab0_active_banners"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        // 2b. Tab 1 (Otimizações) — Estado limpo + Nova Otimização + Hardware longo (regressão ru_RU@1121x700)
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_active_tab(1);
            ui.set_presets(sample_presets());
            ui.set_active_preset("Comp_FPS".into());
            ui.set_hardware_summary("Ryzen 7 7800X3D · 32GB · RTX 4070 Ti SUPER".into());
            ui.set_cpu_tweak_active(true);
            ui.set_cpu_tweak_applied(true);
            ui.set_priority_tweak_active(true);
            ui.set_available_cfg_files(sample_cfg_files());
            ui.set_selected_preferred_cfg("autoexec.cfg".into());
            ui.set_launch_args_text("-novid -high +fps_max 0 +exec autoexec.cfg".into());
            ui.set_has_new_optimization_available(true);
            ui.set_new_optimization_names("Energia da CPU (EPP 0% em Jogo)".into());
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/tab1_new_opt_clean"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        // 2c. Tab 1 (Otimizações) — Tooltip flutuante (opt-tooltip-visible) próximo às bordas
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_active_tab(1);
            ui.set_presets(sample_presets());
            ui.set_active_preset("Comp_FPS".into());
            ui.set_hardware_summary("Ryzen 7 7800X3D · 32GB · RTX 4070 Ti SUPER".into());
            ui.set_cpu_tweak_active(true);
            ui.set_has_new_optimization_available(true);
            let _ = render_at(window, w, h);
            let tree = WindowInner::from_pub(ui.window()).component();
            let base_items = collect_tree(&tree, w as f32, h as f32);
            if let Some(edge_ta) = base_items
                .iter()
                .filter(|n| {
                    is_node_visible(n)
                        && n.kind == ItemKind::TouchArea
                        && n.item_rc
                            .downcast::<TouchArea>()
                            .is_some_and(|t| t.as_pin_ref().enabled())
                        && n.abs_rect.y >= 56.0
                        && n.abs_rect.y <= 240.0
                        && n.abs_rect.w >= 90.0
                        && n.abs_rect.w <= 260.0
                })
                .max_by(|a, b| a.abs_rect.x.total_cmp(&b.abs_rect.x))
            {
                window.dispatch_event(WindowEvent::PointerMoved {
                    position: LogicalPosition::new(
                        edge_ta.abs_rect.x + edge_ta.abs_rect.w * 0.5,
                        edge_ta.abs_rect.y + edge_ta.abs_rect.h * 0.5,
                    ),
                });
                std::thread::sleep(std::time::Duration::from_millis(120));
                check_scene!(
                    ui,
                    w,
                    h,
                    ScenarioMeta {
                        name: &format!("{locale}@{w}x{h}/tab1_opt_tooltip_header_edge"),
                        win_w: w,
                        win_h: h,
                        has_shell: true,
                        has_modal_or_overlay: false,
                        allow_crosshair_swatches: false,
                        expect_accent_cta_pixels: true,
                    }
                );
            }
            if let Some(card_ta) = base_items
                .iter()
                .filter(|n| {
                    is_node_visible(n)
                        && n.kind == ItemKind::TouchArea
                        && n.item_rc
                            .downcast::<TouchArea>()
                            .is_some_and(|t| t.as_pin_ref().enabled())
                        && n.abs_rect.y >= 260.0
                        && n.abs_rect.bottom() <= h as f32 - 30.0
                        && n.abs_rect.w >= 140.0
                        && n.abs_rect.h >= 48.0
                })
                .max_by(|a, b| {
                    (a.abs_rect.x + a.abs_rect.y).total_cmp(&(b.abs_rect.x + b.abs_rect.y))
                })
            {
                window.dispatch_event(WindowEvent::PointerMoved {
                    position: LogicalPosition::new(
                        card_ta.abs_rect.x + card_ta.abs_rect.w * 0.5,
                        card_ta.abs_rect.y + card_ta.abs_rect.h * 0.5,
                    ),
                });
                std::thread::sleep(std::time::Duration::from_millis(120));
                check_scene!(
                    ui,
                    w,
                    h,
                    ScenarioMeta {
                        name: &format!("{locale}@{w}x{h}/tab1_opt_tooltip_card_edge"),
                        win_w: w,
                        win_h: h,
                        has_shell: true,
                        has_modal_or_overlay: false,
                        allow_crosshair_swatches: false,
                        expect_accent_cta_pixels: true,
                    }
                );
            }
            window.dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(-10.0, -10.0),
            });
        }

        // 3. Tab 1 (Otimizações) — Perfil ativo + tweaks aplicados + dropdown .cfg aberto
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_active_tab(1);
            ui.set_presets(sample_presets());
            ui.set_active_preset("Comp_FPS".into());
            ui.set_cpu_tweak_active(true);
            ui.set_cpu_tweak_applied(true);
            ui.set_priority_tweak_active(true);
            ui.set_gpu_accel_tweak_active(true);
            ui.set_available_cfg_files(sample_cfg_files());
            ui.set_selected_preferred_cfg("autoexec.cfg".into());
            ui.set_launch_args_text("-novid -high +fps_max 0 +exec autoexec.cfg".into());
            ui.set_cfg_dropdown_open(true);
            ui.global::<BindsState>().set_show_delete_cfg_prompt(false);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/tab1_cfg_dropdown_open"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        // 4. Tab 1 (Otimizações) — Prompt inline de exclusão de .cfg
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_active_tab(1);
            ui.set_presets(sample_presets());
            ui.set_active_preset("Comp_FPS".into());
            ui.set_available_cfg_files(sample_cfg_files());
            let binds = ui.global::<BindsState>();
            binds.set_delete_cfg_target("practice.cfg".into());
            binds.set_delete_cfg_message("Deseja excluir o arquivo practice.cfg?".into());
            binds.set_show_delete_cfg_prompt(true);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/tab1_delete_cfg_prompt"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        // 5. Tab 2 (Configurar) — Padrão
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_active_tab(2);
            ui.set_active_language(locale.into());
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/tab2_default"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        // 6. Tab 2 (Configurar) — Baixando atualização + Share Toast visível + Auto-record ON
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_active_tab(2);
            ui.set_active_language(locale.into());
            ui.global::<ClipsState>().set_auto_record_on_cs2_launch(true);
            ui.set_update_state(3);
            ui.set_update_available_version("0.28.1".into());
            ui.set_update_download_progress(0.62);
            ui.set_update_status_detail("v0.28.1 — 14.2 MB / 22.8 MB".into());
            ui.set_share_toast_visible(true);
            ui.set_share_toast_message("Link copiado para a área de transferência!".into());
            ui.set_share_toast_is_error(false);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/tab2_downloading_toast"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        // 7. Tab 3 (Ranking CS) — Preview
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_active_tab(3);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/tab3_ranking_preview"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        // 8. BindsView — Modo Lista
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_binds_view(true);
            ui.set_content_is_grid_view(false);
            populate_sample_binds_state(&ui, false);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/binds_list"),
                    win_w: w,
                    win_h: h,
                    has_shell: false,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        // 9. BindsView — Modo Grade + banners de conflito / tecla essencial + busca ativa
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_binds_view(true);
            ui.set_content_is_grid_view(true);
            populate_sample_binds_state(&ui, true);
            let binds = ui.global::<BindsState>();
            binds.set_search_query("smoke".into());
            binds.set_show_conflict_prompt(true);
            binds.set_conflict_message("Conflito detectado em MOUSE4 em autoexec.cfg".into());
            binds.set_show_essential_key_prompt(true);
            binds.set_essential_key_message("Tecla W é essencial para movimentação".into());
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/binds_grid_prompts"),
                    win_w: w,
                    win_h: h,
                    has_shell: false,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        // 9b. BindsView — Painel Desvincular (unbind_panel_open)
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_binds_view(true);
            ui.set_content_is_grid_view(false);
            populate_sample_binds_state(&ui, false);
            let binds = ui.global::<BindsState>();
            binds.set_unbind_panel_open(true);
            binds.set_unbind_preview_line("unbind \"MOUSE4\"".into());
            binds.set_unbind_existing_info("bind \"MOUSE4\" \"noclip\"".into());
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/binds_unbind_panel"),
                    win_w: w,
                    win_h: h,
                    has_shell: false,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        // 9c. BindsView — Painel Restaurar Padrões (restore_defaults_panel_open)
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_binds_view(true);
            ui.set_content_is_grid_view(false);
            populate_sample_binds_state(&ui, false);
            let binds = ui.global::<BindsState>();
            binds.set_restore_defaults_panel_open(true);
            binds.set_restore_defaults_info("Restaurar binds padrão do Counter-Strike 2 para este arquivo.".into());
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/binds_restore_defaults_panel"),
                    win_w: w,
                    win_h: h,
                    has_shell: false,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        // 9d. BindsView — Prompt de exclusão de .cfg (show_delete_cfg_prompt)
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_binds_view(true);
            ui.set_content_is_grid_view(false);
            populate_sample_binds_state(&ui, false);
            let binds = ui.global::<BindsState>();
            binds.set_delete_cfg_target("practice.cfg".into());
            binds.set_delete_cfg_message("Deseja excluir o arquivo practice.cfg?".into());
            binds.set_show_delete_cfg_prompt(true);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/binds_delete_cfg_prompt"),
                    win_w: w,
                    win_h: h,
                    has_shell: false,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        // 10. CrosshairView dentro do MainWindow (seções 0, 1, 2) + contraste em hover
        for sec in 0..=2 {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_crosshair_view(true);
            let ch = ui.global::<CrosshairState>();
            ch.set_active_section(sec);
            ch.set_can_undo(true);
            ch.set_generated_cfg_text("cl_crosshairsize \"2.0\"\ncl_crosshairgap \"1.0\"\ncl_crosshairthickness \"1.0\"".into());
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/crosshair_in_main_sec{sec}"),
                    win_w: w,
                    win_h: h,
                    has_shell: false,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: true,
                    expect_accent_cta_pixels: false,
                }
            );
            if sec == 0 && locale == "pt_BR" && w == 1100 {
                let tree = WindowInner::from_pub(ui.window()).component();
                if let Err(err) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    verify_hover_contrast_for_action_buttons(
                        &tree,
                        window,
                        w,
                        h,
                        &format!("{locale}@{w}x{h}/crosshair_in_main_hover_contrast"),
                    );
                })) {
                    if let Some(msg) = err.downcast_ref::<String>() {
                        failures.push(msg.clone());
                    } else if let Some(msg) = err.downcast_ref::<&str>() {
                        failures.push((*msg).to_string());
                    }
                }
            }
        }

        // 10.1 SensitivityView dentro do MainWindow (Valorant, R6S + DPI separado, erro/feedback)
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_sensitivity_view(true);
            let s = ui.global::<SensitivityState>();
            s.set_source_game_index(0);
            s.set_source_sens_text("0.40".into());
            s.set_source_dpi_text("800".into());
            s.set_target_dpi_text("800".into());
            s.set_same_dpi(true);
            s.set_has_result(true);
            s.set_cs2_sens_display("1.2727".into());
            s.set_cs2_edpi_display("1018".into());
            s.set_cm_360_display("40.82 cm".into());
            s.set_in_360_display("16.07 in".into());
            s.set_console_command("sensitivity 1.2727".into());
            s.set_sens_input_hint("Ex: 0.40".into());
            s.set_game_note(
                "Usa o yaw exato do Valorant (0.07°/count) em relação ao CS2 (0.022°/count) para manter o mesmo cm/360°.".into(),
            );
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/sensitivity_valorant"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_sensitivity_view(true);
            let s = ui.global::<SensitivityState>();
            s.set_source_game_index(1);
            s.set_source_sens_text("10".into());
            s.set_r6_multiplier_text("0.02".into());
            s.set_source_dpi_text("800".into());
            s.set_target_dpi_text("1600".into());
            s.set_same_dpi(false);
            s.set_has_result(true);
            s.set_cs2_sens_display("1.3022".into());
            s.set_cs2_edpi_display("2083".into());
            s.set_cm_360_display("19.95 cm".into());
            s.set_in_360_display("7.85 in".into());
            s.set_console_command("sensitivity 1.3022".into());
            s.set_sens_input_hint("Slider inteiro (ex: 10)".into());
            s.set_game_note(
                "Usa o yaw base do R6S (0.00573°/count no multiplicador 0.02). Ajuste o multiplicador se você alterou o GameSettings.ini.".into(),
            );
            s.set_feedback_is_error(false);
            s.set_feedback_message("Copiado para a área de transferência: sensitivity 1.3022".into());
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/sensitivity_r6_custom_dpi"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_sensitivity_view(true);
            let s = ui.global::<SensitivityState>();
            s.set_source_game_index(3);
            s.set_source_sens_text("150".into());
            s.set_has_result(false);
            s.set_error_message("No PUBG, informe um valor entre 0 e 100.".into());
            s.set_sens_input_hint("Slider geral 0–100 (ex: 40)".into());
            s.set_game_note(
                "O PUBG usa escala exponencial (0–100) na sensibilidade geral (hip-fire). Diferenças de FOV/ADS podem exigir ajuste fino pelo cm/360°.".into(),
            );
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/sensitivity_error_state"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        // 10.2 ClipsView dentro do MainWindow (Biblioteca Lista/Grade com seleção + confirmação, Vazia, Captura & Regras)
        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_clips_view(true);
            ui.set_content_is_grid_view(false);
            let c = ui.global::<ClipsState>();
            c.set_active_subtab(0);
            c.set_is_grid_view(false);
            c.set_runtime_status(1);
            c.set_runtime_status_label("GRAVANDO".into());
            c.set_output_dir_text(r"C:\Users\Player\Videos\CounterRush\Clips".into());
            c.set_library_summary_text("2 clip(s) • 48.5 MB".into());
            c.set_selected_count(1);
            c.set_all_clips_selected(false);
            c.set_selection_summary_text("1 de 2 selecionado(s)".into());
            c.set_pending_delete_count(0);
            c.set_pending_delete_file("clip_20261223_093000_de_inferno_1tap_deagle.mp4".into());
            c.set_clips(ModelRc::new(VecModel::from(vec![
                ClipItemRow {
                    file_name: "clip_20261223_093000_de_inferno_1tap_deagle.mp4".into(),
                    title: "de_inferno — 1-TAP".into(),
                    map_label: "de_inferno".into(),
                    reason_label: "1-TAP".into(),
                    weapon_label: "Desert Eagle".into(),
                    created_display: "23/12/2026 09:30".into(),
                    size_display: "18.2 MB".into(),
                    selected: true,
                },
                ClipItemRow {
                    file_name: "clip_20261220_101500_de_mirage_2k_hs_ak47.mp4".into(),
                    title: "de_mirage — 2K HS".into(),
                    map_label: "de_mirage".into(),
                    reason_label: "2K HS".into(),
                    weapon_label: "AK-47".into(),
                    created_display: "20/12/2026 10:15".into(),
                    size_display: "30.3 MB".into(),
                    selected: false,
                },
            ])));
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/clips_library_with_items"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        {
            let sample_clips = vec![
                ClipItemRow {
                    file_name: "clip_20261223_093000_de_inferno_1tap_deagle.mp4".into(),
                    title: "de_inferno — 1-TAP".into(),
                    map_label: "de_inferno".into(),
                    reason_label: "1-TAP".into(),
                    weapon_label: "Desert Eagle".into(),
                    created_display: "23/12/2026 09:30".into(),
                    size_display: "18.2 MB".into(),
                    selected: true,
                },
                ClipItemRow {
                    file_name: "clip_20261220_101500_de_mirage_2k_hs_ak47.mp4".into(),
                    title: "de_mirage — 2K HS".into(),
                    map_label: "de_mirage".into(),
                    reason_label: "2K HS".into(),
                    weapon_label: "AK-47".into(),
                    created_display: "20/12/2026 10:15".into(),
                    size_display: "30.3 MB".into(),
                    selected: false,
                },
                ClipItemRow {
                    file_name: "clip_20261219_211000_de_dust2_3k_awp.mp4".into(),
                    title: "de_dust2 — 3K".into(),
                    map_label: "de_dust2".into(),
                    reason_label: "3K".into(),
                    weapon_label: "AWP".into(),
                    created_display: "19/12/2026 21:10".into(),
                    size_display: "41.0 MB".into(),
                    selected: true,
                },
                ClipItemRow {
                    file_name: "clip_20261218_184500_de_ancient_ace_m4a1s.mp4".into(),
                    title: "de_ancient — ACE".into(),
                    map_label: "de_ancient".into(),
                    reason_label: "ACE".into(),
                    weapon_label: "M4A1-S".into(),
                    created_display: "18/12/2026 18:45".into(),
                    size_display: "52.4 MB".into(),
                    selected: false,
                },
            ];
            let grid_rows = vec![
                ClipGridRow {
                    cell_0: ClipGridCell {
                        present: true,
                        item: sample_clips[0].clone(),
                    },
                    cell_1: ClipGridCell {
                        present: true,
                        item: sample_clips[1].clone(),
                    },
                    cell_2: ClipGridCell {
                        present: true,
                        item: sample_clips[2].clone(),
                    },
                },
                ClipGridRow {
                    cell_0: ClipGridCell {
                        present: true,
                        item: sample_clips[3].clone(),
                    },
                    cell_1: ClipGridCell {
                        present: false,
                        item: ClipItemRow::default(),
                    },
                    cell_2: ClipGridCell {
                        present: false,
                        item: ClipItemRow::default(),
                    },
                },
            ];
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_clips_view(true);
            ui.set_content_is_grid_view(true);
            let c = ui.global::<ClipsState>();
            c.set_active_subtab(0);
            c.set_is_grid_view(true);
            c.set_runtime_status(1);
            c.set_runtime_status_label("GRAVANDO".into());
            c.set_output_dir_text(r"C:\Users\Player\Videos\CounterRush\Clips".into());
            c.set_library_summary_text("4 clip(s) • 141.9 MB".into());
            c.set_selected_count(2);
            c.set_all_clips_selected(false);
            c.set_selection_summary_text("2 de 4 selecionado(s)".into());
            c.set_pending_delete_file("".into());
            c.set_pending_delete_count(2);
            c.set_clips(ModelRc::new(VecModel::from(sample_clips)));
            c.set_clip_grid_rows(ModelRc::new(VecModel::from(grid_rows)));
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/clips_library_grid_bulk_delete"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_clips_view(true);
            let c = ui.global::<ClipsState>();
            c.set_active_subtab(0);
            c.set_runtime_status(0);
            c.set_runtime_status_label("PARADO".into());
            c.set_output_dir_text(r"C:\Users\Player\Videos\CounterRush\Clips".into());
            c.set_library_summary_text("0 clip(s) • 0 B".into());
            c.set_clips(ModelRc::new(VecModel::from(Vec::<ClipItemRow>::new())));
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/clips_library_empty"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_clips_view(true);
            let c = ui.global::<ClipsState>();
            c.set_active_subtab(1);
            c.set_runtime_status(0);
            c.set_runtime_status_label("PARADO".into());
            c.set_auto_record_on_cs2_launch(true);
            c.set_show_restart_cs2_alert(true);
            c.set_restart_cs2_alert_message(
                "O CS2 está aberto. O jogo só carrega o gamestate_integration_counterrush.cfg na inicialização — reinicie o CS2 para o GSI funcionar."
                    .into(),
            );
            c.set_min_kills(2);
            c.set_headshot_only(true);
            c.set_one_tap_only(true);
            c.set_filter_all_weapons(true);
            c.set_pre_kill_secs(15);
            c.set_post_kill_secs(3);
            c.set_multi_kill_window_secs(12);
            c.set_window_summary_text("Clip ~18s • Buffer: 8 × 5s (40s)".into());
            c.set_encoder_auto(true);
            c.set_encoder_index(1);
            c.set_detected_encoder_label("Detectado automaticamente para AMD Radeon RX 7600: h264_amf".into());
            c.set_capture_mode_hint("Modo de captura: DXGI (ddagrab) • sRGB Full Range (0–255) com reconexão segura.".into());
            c.set_output_dir_text(r"C:\Users\Player\Videos\CounterRush\Clips".into());
            c.set_ffmpeg_path_text("ffmpeg".into());
            c.set_ffmpeg_available(true);
            c.set_ffmpeg_status_text("FFmpeg pronto: ffmpeg | ddagrab: OK | encoders: h264_amf".into());
            c.set_rifle_weapons(ModelRc::new(VecModel::from(vec![
                WeaponChipItem { id: "weapon_ak47".into(), label: "AK-47".into(), selected: true },
                WeaponChipItem { id: "weapon_m4a1_silencer".into(), label: "M4A1-S".into(), selected: true },
                WeaponChipItem { id: "weapon_m4a1".into(), label: "M4A4".into(), selected: true },
                WeaponChipItem { id: "weapon_awp".into(), label: "AWP".into(), selected: true },
                WeaponChipItem { id: "weapon_ssg08".into(), label: "SSG 08".into(), selected: true },
                WeaponChipItem { id: "weapon_famas".into(), label: "FAMAS".into(), selected: true },
            ])));
            c.set_tactical_weapons(ModelRc::new(VecModel::from(vec![
                WeaponChipItem { id: "weapon_galilar".into(), label: "Galil AR".into(), selected: true },
                WeaponChipItem { id: "weapon_aug".into(), label: "AUG".into(), selected: true },
                WeaponChipItem { id: "weapon_sg556".into(), label: "SG 553".into(), selected: true },
                WeaponChipItem { id: "weapon_nova".into(), label: "Nova".into(), selected: true },
                WeaponChipItem { id: "weapon_xm1014".into(), label: "XM1014".into(), selected: true },
                WeaponChipItem { id: "weapon_knife".into(), label: "Faca".into(), selected: true },
            ])));
            c.set_pistol_weapons(ModelRc::new(VecModel::from(vec![
                WeaponChipItem { id: "weapon_deagle".into(), label: "Desert Eagle".into(), selected: true },
                WeaponChipItem { id: "weapon_usp_silencer".into(), label: "USP-S".into(), selected: true },
                WeaponChipItem { id: "weapon_glock".into(), label: "Glock-18".into(), selected: true },
                WeaponChipItem { id: "weapon_p250".into(), label: "P250".into(), selected: true },
                WeaponChipItem { id: "weapon_fiveseven".into(), label: "Five-SeveN".into(), selected: true },
                WeaponChipItem { id: "weapon_tec9".into(), label: "Tec-9".into(), selected: true },
            ])));
            c.set_extra_weapons(ModelRc::new(VecModel::from(vec![
                WeaponChipItem { id: "weapon_cz75a".into(), label: "CZ75-Auto".into(), selected: true },
                WeaponChipItem { id: "weapon_revolver".into(), label: "R8".into(), selected: true },
                WeaponChipItem { id: "weapon_mp9".into(), label: "MP9".into(), selected: true },
                WeaponChipItem { id: "weapon_mac10".into(), label: "MAC-10".into(), selected: true },
                WeaponChipItem { id: "weapon_p90".into(), label: "P90".into(), selected: true },
                WeaponChipItem { id: "weapon_ump45".into(), label: "UMP-45".into(), selected: true },
            ])));
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/clips_capture_rules"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: false,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: true,
                }
            );
        }

        // 11. Todos os 6 Modais
        for is_grid in [false, true] {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_content_is_grid_view(is_grid);
            ui.set_create_modal_error(
                "O nome informado já pertence a outro perfil salvo no CounterRush. Escolha um nome único para continuar."
                    .into(),
            );
            ui.set_show_create_modal(true);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/modal_create_profile_grid_{is_grid}"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_target_delete_profile("Comp_FPS".into());
            ui.set_show_delete_modal(true);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/modal_delete_profile"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_show_no_profile_modal(true);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/modal_no_profile"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_in_development_feature_name("Configs Pro".into());
            ui.set_show_in_development_modal(true);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/modal_in_development"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_new_optimization_names("Energia da CPU (EPP 0% em Jogo)".into());
            ui.set_has_new_optimization_available(true);
            ui.set_show_new_optimization_modal(true);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/modal_new_optimization"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }

        for (mode_name, is_launch, is_restore) in [
            ("opt", false, false),
            ("launch", true, false),
            ("restore", false, true),
        ] {
            for finished in [false, true] {
                let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
                ui.show().unwrap();
                ui.set_auto_optimize_is_launch(is_launch);
                ui.set_auto_optimize_is_restore(is_restore);
                ui.set_auto_optimize_finished(finished);
                ui.set_auto_optimize_progress(if finished { 1.0 } else { 0.55 });
                ui.set_auto_optimize_step_name(if finished {
                    "Sistema otimizado com sucesso!".into()
                } else {
                    "Aplicando MMCSS para baixa latência...".into()
                });
                ui.set_show_auto_optimize_modal(true);
                check_scene!(
                    ui,
                    w,
                    h,
                    ScenarioMeta {
                        name: &format!("{locale}@{w}x{h}/modal_auto_optimize_{mode_name}_finished_{finished}"),
                        win_w: w,
                        win_h: h,
                        has_shell: true,
                        has_modal_or_overlay: true,
                        allow_crosshair_swatches: false,
                        expect_accent_cta_pixels: false,
                    }
                );
            }
        }

        {
            let ui = MainWindow::new().expect("Falha ao instanciar MainWindow");
            ui.show().unwrap();
            ui.set_auto_optimize_is_launch(true);
            ui.set_auto_optimize_is_restore(false);
            ui.set_auto_optimize_finished(false);
            ui.set_auto_optimize_stage_title("TEMPO LIMITE AGUARDANDO A STEAM".into());
            ui.set_auto_optimize_error_message(
                "A Steam abriu, mas não confirmou uma sessão de usuário ativa em até 60s. Faça login na Steam e tente novamente."
                    .into(),
            );
            ui.set_show_auto_optimize_modal(true);
            check_scene!(
                ui,
                w,
                h,
                ScenarioMeta {
                    name: &format!("{locale}@{w}x{h}/modal_auto_optimize_launch_error"),
                    win_w: w,
                    win_h: h,
                    has_shell: true,
                    has_modal_or_overlay: true,
                    allow_crosshair_swatches: false,
                    expect_accent_cta_pixels: false,
                }
            );
        }
    }
}

fn run_crosshair_window_matrix(window: &Rc<MinimalSoftwareWindow>, failures: &mut Vec<String>) {
    let adapter: Rc<dyn WindowAdapter> = window.clone();
    let sizes: [(u32, u32); 3] = [(920, 620), (1100, 700), (1440, 900)];
    for locale in ["pt_BR", "en_US", "ru_RU"] {
        slint::select_bundled_translation(locale)
            .unwrap_or_else(|e| panic!("Falha ao selecionar tradução '{locale}': {e:?}"));

        for &(w, h) in &sizes {
            for sec in 0..=2 {
                let cw = crosshair_standalone::CrosshairWindow::new()
                    .expect("Falha ao instanciar CrosshairWindow");
                cw.show().unwrap();
                let ch = cw.global::<crosshair_standalone::CrosshairState>();
                ch.set_active_section(sec);
                ch.set_can_undo(true);
                ch.set_generated_cfg_text(
                    "cl_crosshairsize \"2.0\"\ncl_crosshairgap \"1.0\"".into(),
                );
                let pixels = render_at(window, w, h);
                let tree = WindowInner::from_pub(cw.window()).component();
                if let Err(err) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    verify_scene(
                        &tree,
                        &adapter,
                        &pixels,
                        ScenarioMeta {
                            name: &format!("{locale}@{w}x{h}/crosshair_window_sec{sec}"),
                            win_w: w,
                            win_h: h,
                            has_shell: false,
                            has_modal_or_overlay: false,
                            allow_crosshair_swatches: true,
                            expect_accent_cta_pixels: false,
                        },
                    );
                })) {
                    if let Some(msg) = err.downcast_ref::<String>() {
                        failures.push(msg.clone());
                    } else if let Some(msg) = err.downcast_ref::<&str>() {
                        failures.push((*msg).to_string());
                    } else {
                        failures.push(format!("Panic desconhecido em {locale}@{w}x{h}/crosshair_window_sec{sec}"));
                    }
                }
                if sec == 0 && locale == "pt_BR" && w == 920 {
                    if let Err(err) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        verify_hover_contrast_for_action_buttons(
                            &tree,
                            window,
                            w,
                            h,
                            &format!("{locale}@{w}x{h}/crosshair_window_hover_contrast"),
                        );
                    })) {
                        if let Some(msg) = err.downcast_ref::<String>() {
                            failures.push(msg.clone());
                        } else if let Some(msg) = err.downcast_ref::<&str>() {
                            failures.push((*msg).to_string());
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn layout_verification_all_locales_and_windows() {
    let _guard = TEST_SERIALIZE.lock().unwrap_or_else(|e| e.into_inner());
    let window = ensure_platform();
    let _context_keeper = MainWindow::new().expect("Falha ao inicializar SlintContext");
    let mut failures = Vec::new();

    for locale in ["pt_BR", "en_US", "ru_RU"] {
        run_main_window_matrix_for_locale(&window, locale, &mut failures);
    }
    run_crosshair_window_matrix(&window, &mut failures);

    assert!(
        failures.is_empty(),
        "Total de cenários com falha: {}\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

fn strip_slint_comments_and_strings(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    while i < bytes.len() {
        if in_string {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if bytes[i] == b'"' {
                in_string = false;
                out.push('"');
            }
            i += 1;
            continue;
        }
        if bytes[i] == b'"' {
            in_string = true;
            out.push('"');
            i += 1;
        } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn collect_slint_files(dir: &Path, files: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_slint_files(&path, files);
            } else if path.extension().and_then(|e| e.to_str()) == Some("slint") {
                files.push(path);
            }
        }
    }
}

fn line_has_inline_color_literal(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if lower.contains("rgb(") || lower.contains("rgba(") {
        return true;
    }
    let bytes = line.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'#' {
            let hex_len = bytes[i + 1..]
                .iter()
                .take_while(|b| b.is_ascii_hexdigit())
                .count();
            if matches!(hex_len, 3 | 4 | 6 | 8) {
                return true;
            }
        }
    }
    false
}

#[test]
fn static_slint_color_token_audit() {
    let ui_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut slint_files = Vec::new();
    collect_slint_files(ui_root, &mut slint_files);

    let mut violations = Vec::new();
    for path in slint_files {
        let rel = path
            .strip_prefix(ui_root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if rel == "theme.slint" {
            continue;
        }

        let src = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("Falha ao ler {rel}: {e}"));
        let stripped = strip_slint_comments_and_strings(&src);

        let is_crosshair_view = rel == "components/crosshair_view.slint";
        for (idx, line) in stripped.lines().enumerate() {
            let trimmed = line.trim();
            if is_crosshair_view
                && (trimmed.contains("chip-color:")
                    || trimmed.contains("preview-main-color:")
                    || trimmed.contains("preview-outline-color:"))
            {
                continue;
            }
            if line_has_inline_color_literal(line) {
                violations.push(format!("{rel}:{}: literal de cor inline proibido: `{trimmed}`", idx + 1));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Literais de cor fora de ui/theme.slint detectados:\n  - {}",
        violations.join("\n  - ")
    );
}
