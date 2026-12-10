use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Vec2};

/// Draws a true superellipse-style corner rather than a circular rounded rectangle.
pub fn squircle(ui: &mut egui::Ui, label: &str, width: f32, height: f32, fill: Color32, text: Color32, selected: bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let surface = if response.is_pointer_button_down_on() {
        fill.gamma_multiply(0.88)
    } else if response.hovered() {
        fill.gamma_multiply(1.08)
    } else {
        fill
    };
    let outline = if selected { Stroke::new(1.0, ui.visuals().selection.bg_fill) } else { Stroke::NONE };
    paint_squircle(ui, rect, surface, outline);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(14.0),
        text,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response
}

pub fn paint_squircle(ui: &egui::Ui, rect: Rect, fill: Color32, stroke: Stroke) {
    let mut points = Vec::with_capacity(64);
    for index in 0..64 {
        let angle = std::f32::consts::TAU * index as f32 / 64.0;
        let cosine = angle.cos();
        let sine = angle.sin();
        // p=4 superellipse: flatter sides and a softer, squarer shoulder.
        let x = cosine.signum() * cosine.abs().sqrt();
        let y = sine.signum() * sine.abs().sqrt();
        points.push(Pos2::new(
            rect.center().x + x * rect.width() * 0.5,
            rect.center().y + y * rect.height() * 0.5,
        ));
    }
    ui.painter().add(Shape::convex_polygon(points, fill, stroke));
}


pub fn squircle_with_icon(
    ui: &mut egui::Ui,
    icon: egui::Image<'static>,
    label: &str,
    width: f32,
    height: f32,
    fill: Color32,
    text: Color32,
    selected: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let surface = if response.is_pointer_button_down_on() {
        fill.gamma_multiply(0.88)
    } else if response.hovered() {
        fill.gamma_multiply(1.08)
    } else {
        fill
    };
    let outline = if selected {
        Stroke::new(1.0, ui.visuals().selection.bg_fill)
    } else {
        Stroke::NONE
    };
    paint_squircle(ui, rect, surface, outline);

    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 13.0, rect.center().y - 9.0),
        Vec2::splat(18.0),
    );
    ui.put(icon_rect, icon.fit_to_exact_size(Vec2::splat(18.0)).tint(text));
    ui.painter().text(
        Pos2::new(rect.left() + 44.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        text,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response
}

pub fn section_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(title).size(25.0).strong());
        if !subtitle.is_empty() {
            ui.label(egui::RichText::new(subtitle).size(13.0).color(crate::theme::palette(ui.visuals().dark_mode).secondary));
        }
    });
}

pub fn icon_text_button(ui: &mut egui::Ui, icon: &str, text: &str) -> Response {
    ui.add(egui::Button::new(format!("{icon}  {text}")).corner_radius(egui::CornerRadius::same(12)))
}
