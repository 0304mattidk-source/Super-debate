use eframe::egui::{self, Color32, CornerRadius, Stroke, Vec2};

#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub field: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub muted: Color32,
    pub border: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub received: Color32,
}

pub const fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            background: Color32::from_rgb(18, 20, 24),
            sidebar: Color32::from_rgb(23, 26, 31),
            surface: Color32::from_rgb(30, 34, 41),
            surface_hover: Color32::from_rgb(42, 47, 56),
            field: Color32::from_rgb(27, 31, 37),
            text: Color32::from_rgb(245, 247, 250),
            secondary: Color32::from_rgb(190, 198, 208),
            muted: Color32::from_rgb(151, 161, 174),
            border: Color32::from_rgb(51, 58, 68),
            accent: Color32::from_rgb(0, 94, 190),
            accent_text: Color32::WHITE,
            success: Color32::from_rgb(69, 190, 133),
            danger: Color32::from_rgb(224, 90, 94),
            received: Color32::from_rgb(35, 40, 48),
        }
    } else {
        Palette {
            background: Color32::from_rgb(244, 246, 249),
            sidebar: Color32::from_rgb(237, 240, 245),
            surface: Color32::from_rgb(255, 255, 255),
            surface_hover: Color32::from_rgb(229, 234, 241),
            field: Color32::from_rgb(255, 255, 255),
            text: Color32::from_rgb(24, 29, 37),
            secondary: Color32::from_rgb(76, 86, 101),
            muted: Color32::from_rgb(95, 106, 122),
            border: Color32::from_rgb(214, 220, 229),
            accent: Color32::from_rgb(0, 94, 190),
            accent_text: Color32::WHITE,
            success: Color32::from_rgb(23, 133, 86),
            danger: Color32::from_rgb(188, 50, 56),
            received: Color32::from_rgb(235, 239, 245),
        }
    }
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = palette(dark);
    let mut visuals = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.panel_fill = p.background;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.field;
    visuals.faint_bg_color = p.surface_hover;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.accent;
    visuals.selection.stroke = Stroke::new(1.0, p.accent_text);
    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.inactive.bg_fill = p.surface;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.secondary);
    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.active.bg_fill = p.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.accent_text);
    visuals.window_corner_radius = CornerRadius::same(18);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(12);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(12);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(12);
    visuals.widgets.active.corner_radius = CornerRadius::same(12);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(13.0, 9.0);
    style.spacing.interact_size = Vec2::new(44.0, 44.0);
    ctx.set_style(style);
}
