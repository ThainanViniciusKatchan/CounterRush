use super::model::{Crosshair, CrosshairStyle, OutlineMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewMode {
    Standard = 0,
    Sniper = 1,
    Ironsight = 2,
}

impl PreviewMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Sniper,
            2 => Self::Ironsight,
            _ => Self::Standard,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewBackground {
    TacticalGrid = 0,
    MirageSand = 1,
    InfernoShadow = 2,
    DustBright = 3,
    SmokeGray = 4,
    HighContrast = 5,
}

impl PreviewBackground {
    pub fn from_u8(v: u8) -> Self {
        match v % 6 {
            1 => Self::MirageSand,
            2 => Self::InfernoShadow,
            3 => Self::DustBright,
            4 => Self::SmokeGray,
            5 => Self::HighContrast,
            _ => Self::TacticalGrid,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TacticalGrid => "Grade Tática",
            Self::MirageSand => "Areia Mirage",
            Self::InfernoShadow => "Sombra Escura",
            Self::DustBright => "Parede Clara",
            Self::SmokeGray => "Smoke Cinza",
            Self::HighContrast => "Alto Contraste",
        }
    }

    pub fn all() -> &'static [PreviewBackground] {
        &[
            Self::TacticalGrid,
            Self::MirageSand,
            Self::InfernoShadow,
            Self::DustBright,
            Self::SmokeGray,
            Self::HighContrast,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct PreviewOptions {
    pub width: u32,
    pub height: u32,
    pub zoom: f32,
    pub background: PreviewBackground,
    pub mode: PreviewMode,
    pub show_target: bool,
    pub simulated_spread: f32,
}

impl Default for PreviewOptions {
    fn default() -> Self {
        Self {
            width: 760,
            height: 196,
            zoom: 2.0,
            background: PreviewBackground::TacticalGrid,
            mode: PreviewMode::Standard,
            show_target: false,
            simulated_spread: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedCrosshair {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy)]
struct Rgba {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl Rgba {
    const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    fn with_alpha(self, alpha_scale: f32) -> Self {
        let scaled = ((self.a as f32) * alpha_scale.clamp(0.0, 1.0)).round() as i32;
        Self {
            a: scaled.clamp(0, 255) as u8,
            ..self
        }
    }
}

struct Canvas {
    width: i32,
    height: i32,
    rgba: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        Self {
            width: w as i32,
            height: h as i32,
            rgba: vec![0; w * h * 4],
        }
    }

    #[inline]
    fn blend_pixel(&mut self, x: i32, y: i32, color: Rgba) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || color.a == 0 {
            return;
        }
        let idx = ((y * self.width + x) * 4) as usize;
        if color.a == 255 {
            self.rgba[idx] = color.r;
            self.rgba[idx + 1] = color.g;
            self.rgba[idx + 2] = color.b;
            self.rgba[idx + 3] = 255;
            return;
        }
        let sa = color.a as f32 / 255.0;
        let inv = 1.0 - sa;
        let dr = self.rgba[idx] as f32;
        let dg = self.rgba[idx + 1] as f32;
        let db = self.rgba[idx + 2] as f32;
        self.rgba[idx] = (color.r as f32 * sa + dr * inv).round().clamp(0.0, 255.0) as u8;
        self.rgba[idx + 1] = (color.g as f32 * sa + dg * inv).round().clamp(0.0, 255.0) as u8;
        self.rgba[idx + 2] = (color.b as f32 * sa + db * inv).round().clamp(0.0, 255.0) as u8;
        self.rgba[idx + 3] = 255;
    }

    fn fill_background(&mut self, bg: PreviewBackground) {
        let w = self.width;
        let h = self.height;
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let max_r = (cx * cx + cy * cy).sqrt().max(1.0);

        for y in 0..h {
            let fy = y as f32 / h.max(1) as f32;
            for x in 0..w {
                let mut color = match bg {
                    PreviewBackground::TacticalGrid => {
                        let grid = x % 32 == 0 || y % 32 == 0;
                        let center_axis = x == w / 2 || y == h / 2;
                        if center_axis {
                            Rgba::new(29, 44, 66, 255)
                        } else if grid {
                            Rgba::new(22, 33, 50, 255)
                        } else {
                            Rgba::new(13, 19, 30, 255)
                        }
                    }
                    PreviewBackground::MirageSand => {
                        let horizon = (h as f32 * 0.62) as i32;
                        if y < horizon {
                            let sky = (16.0 * (1.0 - fy)).round() as i16;
                            Rgba::new(
                                (198 + sky).clamp(0, 255) as u8,
                                (176 + sky).clamp(0, 255) as u8,
                                (140 + sky).clamp(0, 255) as u8,
                                255,
                            )
                        } else {
                            let stripe = if (x + y) % 48 == 0 { -6i16 } else { 0 };
                            Rgba::new(
                                (172 + stripe).clamp(0, 255) as u8,
                                (148 + stripe).clamp(0, 255) as u8,
                                (114 + stripe).clamp(0, 255) as u8,
                                255,
                            )
                        }
                    }
                    PreviewBackground::InfernoShadow => {
                        let seam = x % 40 == 0 || y % 40 == 0;
                        if seam {
                            Rgba::new(34, 41, 52, 255)
                        } else {
                            Rgba::new(24, 29, 38, 255)
                        }
                    }
                    PreviewBackground::DustBright => {
                        let shade = (12.0 * (1.0 - fy)).round() as i16;
                        Rgba::new(
                            (218 + shade).clamp(0, 255) as u8,
                            (204 + shade).clamp(0, 255) as u8,
                            (174 + shade).clamp(0, 255) as u8,
                            255,
                        )
                    }
                    PreviewBackground::SmokeGray => {
                        let dx = x as f32 - cx;
                        let dy = y as f32 - cy;
                        let dist = (dx * dx + dy * dy).sqrt() / max_r;
                        let puff = ((1.0 - dist.min(1.0)) * 28.0).round() as i16;
                        let wave = (((x as f32 * 0.04).sin() + (y as f32 * 0.07).cos()) * 5.0).round() as i16;
                        let base = (112 + puff + wave).clamp(70, 195) as u8;
                        Rgba::new(base, base + 4, base + 9, 255)
                    }
                    PreviewBackground::HighContrast => {
                        let grid = x % 32 == 0 || y % 32 == 0;
                        if grid {
                            Rgba::new(208, 216, 228, 255)
                        } else {
                            Rgba::new(232, 237, 245, 255)
                        }
                    }
                };

                if matches!(bg, PreviewBackground::TacticalGrid | PreviewBackground::InfernoShadow) {
                    let dx = (x as f32 - cx) / cx.max(1.0);
                    let dy = (y as f32 - cy) / cy.max(1.0);
                    let vig = (1.0 - (dx * dx + dy * dy) * 0.12).clamp(0.84, 1.0);
                    color.r = (color.r as f32 * vig) as u8;
                    color.g = (color.g as f32 * vig) as u8;
                    color.b = (color.b as f32 * vig) as u8;
                }

                let idx = ((y * w + x) * 4) as usize;
                self.rgba[idx] = color.r;
                self.rgba[idx + 1] = color.g;
                self.rgba[idx + 2] = color.b;
                self.rgba[idx + 3] = 255;
            }
        }
    }

    fn fill_rect_f(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: Rgba) {
        if color.a == 0 || x1 <= x0 || y1 <= y0 {
            return;
        }
        let min_x = x0.floor().max(0.0) as i32;
        let min_y = y0.floor().max(0.0) as i32;
        let max_x = x1.ceil().min(self.width as f32) as i32;
        let max_y = y1.ceil().min(self.height as f32) as i32;

        for y in min_y..max_y {
            let cy = (y as f32 + 1.0).min(y1) - (y as f32).max(y0);
            if cy <= 0.0 {
                continue;
            }
            for x in min_x..max_x {
                let cx = (x as f32 + 1.0).min(x1) - (x as f32).max(x0);
                if cx <= 0.0 {
                    continue;
                }
                let cov = (cx * cy).clamp(0.0, 1.0);
                self.blend_pixel(x, y, color.with_alpha(cov));
            }
        }
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Rgba) {
        if radius <= 0.0 || color.a == 0 {
            return;
        }
        let min_x = (cx - radius - 1.0).floor().max(0.0) as i32;
        let min_y = (cy - radius - 1.0).floor().max(0.0) as i32;
        let max_x = (cx + radius + 1.0).ceil().min(self.width as f32) as i32;
        let max_y = (cy + radius + 1.0).ceil().min(self.height as f32) as i32;

        for y in min_y..max_y {
            let dy = (y as f32 + 0.5) - cy;
            for x in min_x..max_x {
                let dx = (x as f32 + 0.5) - cx;
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = (radius + 0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_pixel(x, y, color.with_alpha(cov));
                }
            }
        }
    }

    fn stroke_ring(
        &mut self,
        cx: f32,
        cy: f32,
        inner_r: f32,
        outer_r: f32,
        color: Rgba,
        half_top_left_only: bool,
    ) {
        if outer_r <= inner_r || color.a == 0 {
            return;
        }
        let min_x = (cx - outer_r - 1.0).floor().max(0.0) as i32;
        let min_y = (cy - outer_r - 1.0).floor().max(0.0) as i32;
        let max_x = (cx + outer_r + 1.0).ceil().min(self.width as f32) as i32;
        let max_y = (cy + outer_r + 1.0).ceil().min(self.height as f32) as i32;

        for y in min_y..max_y {
            let dy = (y as f32 + 0.5) - cy;
            for x in min_x..max_x {
                let dx = (x as f32 + 0.5) - cx;
                if half_top_left_only && (dx > 0.5 && dy > 0.5) {
                    continue;
                }
                let dist = (dx * dx + dy * dy).sqrt();
                let cov_outer = (outer_r + 0.5 - dist).clamp(0.0, 1.0);
                let cov_inner = (dist - inner_r + 0.5).clamp(0.0, 1.0);
                let cov = cov_outer.min(cov_inner);
                if cov > 0.0 {
                    self.blend_pixel(x, y, color.with_alpha(cov));
                }
            }
        }
    }

    fn draw_target_silhouette(&mut self, cx: f32, cy: f32) {
        let body = Rgba::new(56, 74, 96, 220);
        let head = Rgba::new(71, 92, 118, 235);
        let rim = Rgba::new(148, 163, 184, 90);

        self.fill_circle(cx, cy, 13.0, rim);
        self.fill_circle(cx, cy, 12.0, head);
        self.fill_rect_f(cx - 26.0, cy + 14.0, cx + 26.0, cy + 72.0, body);
        self.fill_rect_f(cx - 26.0, cy + 14.0, cx + 26.0, cy + 15.5, rim);
    }
}

fn draw_outlined_rect(
    canvas: &mut Canvas,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    fill: Rgba,
    outline_mode: OutlineMode,
    outline_color: Rgba,
    outline_thick: f32,
) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    match outline_mode {
        OutlineMode::Off => {}
        OutlineMode::Full => {
            if outline_thick > 0.0 && outline_color.a > 0 {
                canvas.fill_rect_f(
                    x0 - outline_thick,
                    y0 - outline_thick,
                    x1 + outline_thick,
                    y1 + outline_thick,
                    outline_color,
                );
            }
        }
        OutlineMode::Half => {
            if outline_thick > 0.0 && outline_color.a > 0 {
                canvas.fill_rect_f(
                    x0 - outline_thick,
                    y0 - outline_thick,
                    x1,
                    y0,
                    outline_color,
                );
                canvas.fill_rect_f(
                    x0 - outline_thick,
                    y0,
                    x0,
                    y1,
                    outline_color,
                );
            }
        }
    }
    canvas.fill_rect_f(x0, y0, x1, y1, fill);
}

fn draw_cross_arms(
    canvas: &mut Canvas,
    cx: f32,
    cy: f32,
    gap: f32,
    len: f32,
    thick: f32,
    t_style: bool,
    fill: Rgba,
    outline_mode: OutlineMode,
    outline_color: Rgba,
    outline_thick: f32,
) {
    if len <= 0.0 || thick <= 0.0 {
        return;
    }
    let half_t = thick * 0.5;
    let g = gap;

    // Direita
    draw_outlined_rect(
        canvas,
        cx + g,
        cy - half_t,
        cx + g + len,
        cy + half_t,
        fill,
        outline_mode,
        outline_color,
        outline_thick,
    );
    // Esquerda
    draw_outlined_rect(
        canvas,
        cx - g - len,
        cy - half_t,
        cx - g,
        cy + half_t,
        fill,
        outline_mode,
        outline_color,
        outline_thick,
    );
    // Baixo
    draw_outlined_rect(
        canvas,
        cx - half_t,
        cy + g,
        cx + half_t,
        cy + g + len,
        fill,
        outline_mode,
        outline_color,
        outline_thick,
    );
    // Cima (omitida quando T-Style estiver ativo)
    if !t_style {
        draw_outlined_rect(
            canvas,
            cx - half_t,
            cy - g - len,
            cx + half_t,
            cy - g,
            fill,
            outline_mode,
            outline_color,
            outline_thick,
        );
    }
}

fn draw_quad_corners(
    canvas: &mut Canvas,
    cx: f32,
    cy: f32,
    offset: f32,
    arm_len: f32,
    thick: f32,
    fill: Rgba,
    outline_mode: OutlineMode,
    outline_color: Rgba,
    outline_thick: f32,
) {
    let off = offset.max(2.0);
    let len = arm_len.max(2.0);
    let t = thick.max(1.0);

    let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    for (sx, sy) in corners {
        let vx0 = if sx < 0.0 { cx - off - t } else { cx + off };
        let vx1 = vx0 + t;
        let vy0 = if sy < 0.0 { cy - off - len } else { cy + off };
        let vy1 = if sy < 0.0 { cy - off } else { cy + off + len };

        let hx0 = if sx < 0.0 { cx - off - len } else { cx + off };
        let hx1 = if sx < 0.0 { cx - off } else { cx + off + len };
        let hy0 = if sy < 0.0 { cy - off - t } else { cy + off };
        let hy1 = hy0 + t;

        draw_outlined_rect(
            canvas,
            vx0,
            vy0,
            vx1,
            vy1,
            fill,
            outline_mode,
            outline_color,
            outline_thick,
        );
        draw_outlined_rect(
            canvas,
            hx0,
            hy0,
            hx1,
            hy1,
            fill,
            outline_mode,
            outline_color,
            outline_thick,
        );
    }
}

fn draw_dot(
    canvas: &mut Canvas,
    cx: f32,
    cy: f32,
    size: f32,
    fill: Rgba,
    outline_mode: OutlineMode,
    outline_color: Rgba,
    outline_thick: f32,
) {
    let half = (size.max(1.5)) * 0.5;
    draw_outlined_rect(
        canvas,
        cx - half,
        cy - half,
        cx + half,
        cy + half,
        fill,
        outline_mode,
        outline_color,
        outline_thick,
    );
}

fn draw_sniper_scope(canvas: &mut Canvas, x: &Crosshair, options: &PreviewOptions) {
    let w = canvas.width as f32;
    let h = canvas.height as f32;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let scope_r = (h * 0.47).max(40.0);

    let zoom_factor = options.zoom.clamp(1.0, 4.0) * 0.75;
    let line_w = (x.sniper_width.max(1.0) * zoom_factor).clamp(1.0, 28.0);
    let spread = options.simulated_spread.clamp(0.0, 1.0);
    let blur = if x.sniper_show_normal_inaccuracy {
        2.5 + spread * 8.0
    } else {
        spread * 6.0
    };

    if blur > 0.2 {
        let haze = Rgba::new(10, 14, 20, 75);
        canvas.fill_rect_f(0.0, cy - line_w * 0.5 - blur, w, cy + line_w * 0.5 + blur, haze);
        canvas.fill_rect_f(cx - line_w * 0.5 - blur, 0.0, cx + line_w * 0.5 + blur, h, haze);
    }

    let line_col = Rgba::new(8, 10, 14, 245);
    canvas.fill_rect_f(0.0, cy - line_w * 0.5, w, cy + line_w * 0.5, line_col);
    canvas.fill_rect_f(cx - line_w * 0.5, 0.0, cx + line_w * 0.5, h, line_col);

    for py in 0..canvas.height {
        let dy = (py as f32 + 0.5) - cy;
        for px in 0..canvas.width {
            let dx = (px as f32 + 0.5) - cx;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > scope_r - 2.0 {
                let alpha = ((dist - (scope_r - 2.0)) / 3.0).clamp(0.0, 1.0);
                canvas.blend_pixel(px, py, Rgba::new(5, 7, 11, (alpha * 225.0) as u8));
            }
        }
    }
}

fn draw_ironsight_preview(canvas: &mut Canvas, x: &Crosshair, options: &PreviewOptions) {
    let cx = canvas.width as f32 * 0.5;
    let cy = canvas.height as f32 * 0.5;
    let zoom = options.zoom.clamp(1.0, 4.0);
    let ring_r = 30.0 + zoom * 5.0;

    canvas.stroke_ring(cx, cy, ring_r - 3.0, ring_r, Rgba::new(15, 22, 34, 210), false);
    canvas.fill_rect_f(cx - ring_r - 12.0, cy - 1.0, cx - ring_r + 1.0, cy + 1.0, Rgba::new(15, 22, 34, 190));
    canvas.fill_rect_f(cx + ring_r - 1.0, cy - 1.0, cx + ring_r + 12.0, cy + 1.0, Rgba::new(15, 22, 34, 190));

    let dot_color = if x.ironsight_use_crosshair_color {
        Rgba::new(x.color_r, x.color_g, x.color_b, x.color_a)
    } else {
        Rgba::new(52, 211, 153, 240)
    };
    let dot_r = (x.ironsight_dot_scale.clamp(0.1, 2.0) * 2.2 * zoom).max(1.5);
    if dot_color.a > 20 {
        canvas.fill_circle(cx, cy, dot_r + 1.0, Rgba::new(0, 0, 0, 140));
    }
    canvas.fill_circle(cx, cy, dot_r, dot_color);
}

/// Renderiza a prévia RGBA8 da mira para exibição na interface.
pub fn render_crosshair_preview(
    crosshair: &Crosshair,
    options: &PreviewOptions,
) -> RenderedCrosshair {
    let mut x = crosshair.clone();
    x.clamp_fields();

    let width = options.width.max(16);
    let height = options.height.max(16);
    let mut canvas = Canvas::new(width, height);
    canvas.fill_background(options.background);

    let mut cx = width as f32 * 0.5;
    let mut cy = height as f32 * 0.5;

    if options.show_target {
        canvas.draw_target_silhouette(cx, cy);
    }

    match options.mode {
        PreviewMode::Sniper => {
            draw_sniper_scope(&mut canvas, &x, options);
            return RenderedCrosshair {
                width,
                height,
                rgba: canvas.rgba,
            };
        }
        PreviewMode::Ironsight => {
            draw_ironsight_preview(&mut canvas, &x, options);
            return RenderedCrosshair {
                width,
                height,
                rgba: canvas.rgba,
            };
        }
        PreviewMode::Standard => {}
    }

    let spread = options.simulated_spread.clamp(0.0, 1.0);
    let res_scale = (1080.0 / x.screen_height.max(240.0)).clamp(0.25, 4.5);
    let zoom = options.zoom.clamp(1.0, 4.0);
    let px_scale = res_scale * zoom;

    if x.follow_recoil && spread > 0.0 {
        cy -= spread * 9.0 * zoom;
        cx += (spread * std::f32::consts::PI).sin() * 2.5 * zoom;
    }

    let len = (x.length * px_scale).max(0.0);
    let thick = (x.thickness * px_scale).max(0.0);
    let base_gap = x.gap * px_scale;
    let spread_limit_px = x.dynamic_spread_limit * px_scale;
    let raw_dynamic_add = spread * 24.0 * px_scale;
    let dynamic_add = raw_dynamic_add.min(spread_limit_px);

    let main_color = Rgba::new(x.color_r, x.color_g, x.color_b, x.color_a);
    let outline_color = Rgba::new(x.outline_r, x.outline_g, x.outline_b, x.outline_a);
    let outline_thick = if x.outline == OutlineMode::Off {
        0.0
    } else {
        (x.outlinethickness * px_scale).clamp(0.5, 12.0)
    };

    match x.style {
        CrosshairStyle::DynamicCross => {
            let eff_gap = (base_gap + dynamic_add).max(0.0);
            draw_cross_arms(
                &mut canvas,
                cx,
                cy,
                eff_gap,
                len,
                thick.max(1.0),
                x.t_style,
                main_color,
                x.outline,
                outline_color,
                outline_thick,
            );
            if x.dot {
                draw_dot(
                    &mut canvas,
                    cx,
                    cy,
                    thick.max(1.5),
                    main_color,
                    x.outline,
                    outline_color,
                    outline_thick,
                );
            }
        }
        CrosshairStyle::DynamicCircle | CrosshairStyle::StaticCircle => {
            let extra = if matches!(x.style, CrosshairStyle::DynamicCircle) {
                dynamic_add
            } else {
                0.0
            };
            let inner_r = (base_gap.max(0.0) + len * 0.65 + extra).max(2.0 * px_scale);
            let outer_r = inner_r + thick.max(1.2);
            if x.outline != OutlineMode::Off && outline_thick > 0.0 {
                canvas.stroke_ring(
                    cx,
                    cy,
                    (inner_r - outline_thick).max(0.0),
                    outer_r + outline_thick,
                    outline_color,
                    x.outline == OutlineMode::Half,
                );
            }
            canvas.stroke_ring(cx, cy, inner_r, outer_r, main_color, false);
            if x.dot {
                draw_dot(
                    &mut canvas,
                    cx,
                    cy,
                    thick.max(1.5),
                    main_color,
                    x.outline,
                    outline_color,
                    outline_thick,
                );
            }
        }
        CrosshairStyle::DynamicCrossLegacy => {
            let inner_color = main_color.with_alpha(x.dynamic_splitalpha_innermod.clamp(0.15, 1.0));
            let outer_color = main_color.with_alpha(x.dynamic_splitalpha_outermod.clamp(0.3, 1.0));
            let split_gap = (base_gap + x.dynamic_splitdist * px_scale + dynamic_add).max(0.0);
            let outer_len = (len * x.dynamic_maxdist_splitratio.clamp(0.15, 1.0)).max(1.0);

            draw_cross_arms(
                &mut canvas,
                cx,
                cy,
                base_gap.max(0.0),
                len,
                thick.max(1.0),
                x.t_style,
                inner_color,
                x.outline,
                outline_color,
                outline_thick,
            );
            draw_cross_arms(
                &mut canvas,
                cx,
                cy,
                split_gap + len * 0.5,
                outer_len,
                thick.max(1.0),
                x.t_style,
                outer_color,
                x.outline,
                outline_color,
                outline_thick,
            );
            if x.dot {
                draw_dot(
                    &mut canvas,
                    cx,
                    cy,
                    thick.max(1.5),
                    main_color,
                    x.outline,
                    outline_color,
                    outline_thick,
                );
            }
        }
        CrosshairStyle::StaticCross | CrosshairStyle::StaticCrossShotFeedback => {
            let shot_kick = if matches!(x.style, CrosshairStyle::StaticCrossShotFeedback) {
                (spread * 10.0 * px_scale).min(spread_limit_px)
            } else {
                0.0
            };
            let eff_gap = (base_gap + shot_kick).max(0.0);
            draw_cross_arms(
                &mut canvas,
                cx,
                cy,
                eff_gap,
                len,
                thick.max(1.0),
                x.t_style,
                main_color,
                x.outline,
                outline_color,
                outline_thick,
            );
            if x.dot {
                draw_dot(
                    &mut canvas,
                    cx,
                    cy,
                    thick.max(1.5),
                    main_color,
                    x.outline,
                    outline_color,
                    outline_thick,
                );
            }
        }
        CrosshairStyle::DotOnly => {
            let dot_size = (thick + len * 0.35).max(2.0 * px_scale);
            draw_dot(
                &mut canvas,
                cx,
                cy,
                dot_size,
                main_color,
                x.outline,
                outline_color,
                outline_thick,
            );
        }
        CrosshairStyle::DynamicQuad | CrosshairStyle::StaticQuad => {
            let extra = if matches!(x.style, CrosshairStyle::DynamicQuad) {
                dynamic_add
            } else {
                0.0
            };
            let offset = (base_gap.abs() + extra).max(2.0 * px_scale);
            draw_quad_corners(
                &mut canvas,
                cx,
                cy,
                offset,
                len.max(2.0 * px_scale),
                thick.max(1.0),
                main_color,
                x.outline,
                outline_color,
                outline_thick,
            );
            if x.dot {
                draw_dot(
                    &mut canvas,
                    cx,
                    cy,
                    thick.max(1.5),
                    main_color,
                    x.outline,
                    outline_color,
                    outline_thick,
                );
            }
        }
        CrosshairStyle::StaticSquare => {
            let half = (base_gap.abs() + len).max(4.0 * px_scale);
            let t = thick.max(1.0);
            draw_outlined_rect(
                &mut canvas,
                cx - half,
                cy - half,
                cx + half,
                cy - half + t,
                main_color,
                x.outline,
                outline_color,
                outline_thick,
            );
            draw_outlined_rect(
                &mut canvas,
                cx - half,
                cy + half - t,
                cx + half,
                cy + half,
                main_color,
                x.outline,
                outline_color,
                outline_thick,
            );
            draw_outlined_rect(
                &mut canvas,
                cx - half,
                cy - half + t,
                cx - half + t,
                cy + half - t,
                main_color,
                x.outline,
                outline_color,
                outline_thick,
            );
            draw_outlined_rect(
                &mut canvas,
                cx + half - t,
                cy - half + t,
                cx + half,
                cy + half - t,
                main_color,
                x.outline,
                outline_color,
                outline_thick,
            );
            if x.dot {
                draw_dot(
                    &mut canvas,
                    cx,
                    cy,
                    thick.max(1.5),
                    main_color,
                    x.outline,
                    outline_color,
                    outline_thick,
                );
            }
        }
    }

    RenderedCrosshair {
        width,
        height,
        rgba: canvas.rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_diff_pixels(a: &[u8], b: &[u8]) -> usize {
        a.chunks_exact(4)
            .zip(b.chunks_exact(4))
            .filter(|(pa, pb)| pa != pb)
            .count()
    }

    #[test]
    fn test_render_all_styles_produce_valid_buffers_and_visible_pixels() {
        let empty_opts = PreviewOptions {
            width: 160,
            height: 120,
            zoom: 2.0,
            background: PreviewBackground::TacticalGrid,
            mode: PreviewMode::Standard,
            show_target: false,
            simulated_spread: 0.0,
        };
        let invisible_crosshair = Crosshair {
            color_a: 0,
            outline: OutlineMode::Off,
            ..Crosshair::default()
        };
        let blank_bg = render_crosshair_preview(&invisible_crosshair, &empty_opts);
        assert_eq!(blank_bg.rgba.len(), 160 * 120 * 4);

        for &style in CrosshairStyle::all() {
            let x = Crosshair {
                style,
                length: 4.0,
                thickness: 2.0,
                gap: 2.0,
                dot: true,
                ..Crosshair::default()
            };
            let rendered = render_crosshair_preview(&x, &empty_opts);
            assert_eq!(rendered.rgba.len(), 160 * 120 * 4);
            assert!(
                count_diff_pixels(&blank_bg.rgba, &rendered.rgba) > 0,
                "Estilo {:?} não desenhou pixels visíveis",
                style
            );
        }
    }

    #[test]
    fn test_outline_modes_off_full_half_are_visually_distinct() {
        let opts = PreviewOptions {
            width: 140,
            height: 100,
            zoom: 2.0,
            background: PreviewBackground::HighContrast,
            mode: PreviewMode::Standard,
            show_target: false,
            simulated_spread: 0.0,
        };
        let off = render_crosshair_preview(
            &Crosshair {
                outline: OutlineMode::Off,
                length: 5.0,
                thickness: 2.0,
                ..Crosshair::default()
            },
            &opts,
        );
        let full = render_crosshair_preview(
            &Crosshair {
                outline: OutlineMode::Full,
                length: 5.0,
                thickness: 2.0,
                ..Crosshair::default()
            },
            &opts,
        );
        let half = render_crosshair_preview(
            &Crosshair {
                outline: OutlineMode::Half,
                length: 5.0,
                thickness: 2.0,
                ..Crosshair::default()
            },
            &opts,
        );

        assert!(count_diff_pixels(&off.rgba, &full.rgba) > 0);
        assert!(count_diff_pixels(&off.rgba, &half.rgba) > 0);
        assert!(count_diff_pixels(&full.rgba, &half.rgba) > 0);
    }

    #[test]
    fn test_sniper_ironsight_target_and_spread_modes() {
        let base_opts = PreviewOptions {
            width: 160,
            height: 120,
            zoom: 2.0,
            background: PreviewBackground::MirageSand,
            mode: PreviewMode::Standard,
            show_target: false,
            simulated_spread: 0.0,
        };
        let x = Crosshair {
            style: CrosshairStyle::DynamicCross,
            length: 4.0,
            thickness: 2.0,
            ..Crosshair::default()
        };

        let static_shot = render_crosshair_preview(&x, &base_opts);
        let spread_shot = render_crosshair_preview(
            &x,
            &PreviewOptions {
                simulated_spread: 0.8,
                ..base_opts.clone()
            },
        );
        assert!(count_diff_pixels(&static_shot.rgba, &spread_shot.rgba) > 0);

        let with_target = render_crosshair_preview(
            &x,
            &PreviewOptions {
                show_target: true,
                ..base_opts.clone()
            },
        );
        assert!(count_diff_pixels(&static_shot.rgba, &with_target.rgba) > 0);

        let sniper = render_crosshair_preview(
            &x,
            &PreviewOptions {
                mode: PreviewMode::Sniper,
                ..base_opts.clone()
            },
        );
        assert!(count_diff_pixels(&static_shot.rgba, &sniper.rgba) > 0);

        let ironsight = render_crosshair_preview(
            &x,
            &PreviewOptions {
                mode: PreviewMode::Ironsight,
                ..base_opts
            },
        );
        assert!(count_diff_pixels(&static_shot.rgba, &ironsight.rgba) > 0);
    }
}
