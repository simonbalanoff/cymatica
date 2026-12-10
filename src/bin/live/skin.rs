use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

pub const INK: Color32 = Color32::from_rgb(10, 15, 19);
pub const PANEL: Color32 = Color32::from_rgb(18, 25, 30);
pub const PAPER: Color32 = Color32::from_rgb(233, 231, 220);
pub const MUTED: Color32 = Color32::from_rgb(143, 157, 160);
pub const LINE: Color32 = Color32::from_rgb(39, 51, 56);
pub const ACCENT: Color32 = Color32::from_rgb(157, 214, 195);

pub fn apply(context: &egui::Context) {
    let mut style = (*context.style_of(egui::Theme::Dark)).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = INK;
    style.visuals.window_fill = PANEL;
    style.visuals.override_text_color = Some(PAPER);
    style.visuals.selection.bg_fill = Color32::from_rgb(47, 74, 67);
    style.visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(27, 37, 42);
    style.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(39, 53, 57);
    style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(30, 43, 47);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, MUTED.gamma_multiply(0.65));
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(51, 74, 69);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(11.0, 6.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.slider_width = 100.0;
    style.spacing.scroll.bar_width = 4.0;
    style.spacing.scroll.floating = true;
    style.animation_time = 0.16;
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(12.0));
    context.set_theme(egui::Theme::Dark);
    context.set_style_of(egui::Theme::Dark, style);
}

pub fn caption(ui: &mut egui::Ui, label: &str) {
    ui.label(RichText::new(label).size(10.0).color(MUTED));
}

pub fn chip(ui: &mut egui::Ui, label: &str, selected: bool, color: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(11.0).color(if selected {
            color
        } else {
            MUTED
        }))
        .fill(if selected {
            color.gamma_multiply(0.13)
        } else {
            Color32::TRANSPARENT
        })
        .stroke(Stroke::new(
            1.0,
            if selected {
                color.gamma_multiply(0.45)
            } else {
                LINE
            },
        ))
        .corner_radius(6.0),
    )
}

pub fn logo(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    for i in 0..3 {
        let angle = i as f32 * std::f32::consts::TAU / 3.0;
        let points = (0..=56)
            .map(|j| {
                let t = j as f32 * std::f32::consts::TAU / 56.0;
                center + Vec2::angled(t + angle) * radius * (0.62 + 0.32 * (t * 2.0).cos())
            })
            .collect::<Vec<_>>();
        painter.add(egui::Shape::line(points, Stroke::new(0.85, color)));
    }
}

pub fn dial(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    logarithmic: bool,
    unit: &str,
    color: Color32,
) -> bool {
    let start = *range.start();
    let end = *range.end();
    let original = *value;
    let secondary = label == "ROTATION";
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(132.0, if secondary { 84.0 } else { 118.0 }),
        Sense::click_and_drag(),
    );
    let reset = match label {
        "FREQUENCY" => 110.0,
        "SAND" => 50.0,
        _ => 0.0_f64.clamp(start, end),
    };
    let mut normalized = if logarithmic {
        (*value / start).ln() / (end / start).ln()
    } else {
        (*value - start) / (end - start)
    };
    let fine = ui.input(|i| i.modifiers.shift);
    if response.clicked() {
        response.request_focus();
    }
    if response.dragged() {
        normalized += (response.drag_delta().x - response.drag_delta().y) as f64
            * if fine { 0.0006 } else { 0.004 };
    }
    if response.hovered() {
        normalized += ui.input_mut(|i| {
            let delta = i.smooth_scroll_delta.y;
            i.smooth_scroll_delta.y = 0.0;
            delta
        }) as f64
            * 0.001;
    }
    if response.has_focus() {
        ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)
            {
                normalized += 0.01;
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)
            {
                normalized -= 0.01;
            }
        });
    }
    normalized = normalized.clamp(0.0, 1.0);
    *value = if logarithmic {
        start * (end / start).powf(normalized)
    } else {
        start + normalized * (end - start)
    };
    if response.double_clicked() {
        *value = reset;
    }
    response.context_menu(|ui| {
        caption(ui, label);
        ui.add(
            egui::DragValue::new(value)
                .range(start..=end)
                .speed(if logarithmic { 0.1 } else { 0.5 })
                .suffix(unit),
        );
        if ui.button("Reset").clicked() {
            *value = reset;
            ui.close();
        }
    });
    normalized = if logarithmic {
        (*value / start).ln() / (end / start).ln()
    } else {
        (*value - start) / (end - start)
    };
    let painter = ui.painter_at(rect);
    let center = rect.center() + Vec2::new(0.0, 4.0);
    let r = if secondary { 25.0 } else { 36.0 };
    let hover = ui.ctx().animate_bool(
        response.id.with("hover"),
        response.hovered() || response.dragged(),
    );
    painter.circle_filled(
        center + Vec2::new(0.0, 3.0),
        r + 2.0,
        Color32::from_black_alpha(80),
    );
    for i in (0..12).rev() {
        let fraction = i as f32 / 11.0;
        painter.circle_filled(
            center - Vec2::new(0.0, (1.0 - fraction) * 2.0),
            r * fraction.max(0.1),
            Color32::from_rgb(
                (29.0 + (1.0 - fraction) * 8.0) as u8,
                (39.0 + (1.0 - fraction) * 8.0) as u8,
                (44.0 + (1.0 - fraction) * 8.0) as u8,
            ),
        );
    }
    painter.circle_stroke(
        center,
        r,
        Stroke::new(
            1.0,
            if response.has_focus() {
                color
            } else {
                Color32::from_rgb(69, 83, 86)
            },
        ),
    );
    for i in 0..=32 {
        let angle = std::f32::consts::PI * 0.75 + i as f32 / 32.0 * std::f32::consts::PI * 1.5;
        let direction = Vec2::angled(angle);
        painter.line_segment(
            [
                center + direction * (r + 6.0),
                center + direction * (r + if i % 4 == 0 { 10.0 } else { 8.0 }),
            ],
            Stroke::new(
                1.0,
                if i as f64 / 32.0 <= normalized {
                    color.gamma_multiply(0.75 + hover * 0.25)
                } else {
                    LINE
                },
            ),
        );
    }
    let angle = std::f32::consts::PI * 0.75 + normalized as f32 * std::f32::consts::PI * 1.5;
    painter.line_segment(
        [
            center + Vec2::angled(angle) * 26.0,
            center + Vec2::angled(angle) * 31.0,
        ],
        Stroke::new(2.0, color),
    );
    let number = if label == "FREQUENCY" {
        format!("{value:.1}")
    } else if label == "STEREO" {
        if value.abs() < 0.02 {
            "C".into()
        } else {
            format!(
                "{}{:.0}",
                if *value < 0.0 { "L" } else { "R" },
                value.abs() * 100.0
            )
        }
    } else {
        format!("{value:.0}{unit}")
    };
    painter.text(
        center - Vec2::new(0.0, if unit == "Hz" { 3.0 } else { 0.0 }),
        egui::Align2::CENTER_CENTER,
        number,
        egui::FontId::proportional(if secondary { 16.0 } else { 20.0 }),
        PAPER,
    );
    if unit == "Hz" {
        painter.text(
            center + Vec2::new(0.0, 14.0),
            egui::Align2::CENTER_CENTER,
            "Hz",
            egui::FontId::monospace(9.0),
            MUTED,
        );
    }
    painter.text(
        Pos2::new(center.x, rect.top() + 2.0),
        egui::Align2::CENTER_TOP,
        label,
        egui::FontId::proportional(10.0),
        MUTED,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Slider,
            true,
            format!("{label}: {value:.1} {unit}"),
        )
    });
    response.on_hover_cursor(egui::CursorIcon::ResizeVertical).on_hover_text("Drag or scroll to adjust · Shift for fine control\nRight-click to type a value · Double-click to reset\nArrow keys adjust the focused dial");
    (*value - original).abs() > 1e-9
}

pub fn eye(ui: &mut egui::Ui, visible: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 5.0, LINE);
    }
    let center = rect.center();
    let color = if visible {
        MUTED
    } else {
        PAPER.gamma_multiply(0.4)
    };
    let points = (0..=32)
        .map(|i| {
            let t = i as f32 / 32.0 * std::f32::consts::TAU;
            center + Vec2::new(t.cos() * 8.0, t.sin() * 4.5)
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(points, Stroke::new(1.0, color)));
    ui.painter().circle_filled(center, 2.0, color);
    if !visible {
        ui.painter().line_segment(
            [center - Vec2::splat(7.0), center + Vec2::splat(7.0)],
            Stroke::new(1.0, PAPER),
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            if visible { "Hide plate" } else { "Show plate" },
        )
    });
    response.on_hover_text(if visible {
        "Hide this visual layer"
    } else {
        "Show this visual layer"
    })
}

pub fn meter(painter: &egui::Painter, rect: Rect, level: f32, color: Color32) {
    let bars = 12;
    let width = (rect.width() - (bars - 1) as f32 * 2.0) / bars as f32;
    for i in 0..bars {
        let x = rect.left() + i as f32 * (width + 2.0);
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(width, rect.height())),
            1.0,
            if i as f32 / (bars as f32) < level {
                color
            } else {
                LINE
            },
        );
    }
}
