use super::audio_device::{AudioDevice, Controls};
use cymatica::music::{self, Mood, Pattern, Settings, Transport};
use cymatica::sand::{MAX_LAYERS, Pit, Program, write_world_at};
use eframe::egui::{self, Color32, Pos2, RichText, Sense, Stroke, Vec2};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::sync::{Arc, atomic::Ordering, mpsc::Receiver};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const INK: Color32 = Color32::from_rgb(9, 12, 20);
const PANEL: Color32 = Color32::from_rgb(17, 21, 32);
const PAPER: Color32 = Color32::from_rgb(234, 233, 226);
const MUTED: Color32 = Color32::from_rgb(123, 137, 158);
const COLORS: [Color32; 8] = [
    Color32::from_rgb(239, 188, 116),
    Color32::from_rgb(106, 215, 204),
    Color32::from_rgb(177, 157, 245),
    Color32::from_rgb(244, 134, 164),
    Color32::from_rgb(142, 204, 153),
    Color32::from_rgb(121, 172, 244),
    Color32::from_rgb(242, 142, 95),
    Color32::from_rgb(225, 224, 207),
];

struct Layer {
    pit: Pit,
    name: String,
    color: Color32,
    rotation: f64,
    pan: f64,
    visible: bool,
}

impl Layer {
    fn new(index: usize, frequency: f64, amount: f64, rotation: f64, color: Color32) -> Self {
        let mut pit = Pit::new(42 + index as u64 * 173);
        pit.frequency = frequency;
        pit.set_amount(amount);
        for _ in 0..100 {
            pit.step(0.04);
        }
        Self {
            pit,
            name: format!("Plate {:02}", index + 1),
            color,
            rotation,
            pan: 0.0,
            visible: true,
        }
    }

    fn point(&self, grain: [f64; 2], position: Transport, index: usize) -> [f64; 2] {
        let angle = music::rotation(self.rotation, position, index).to_radians();
        let x = grain[0] - 0.5;
        let y = grain[1] - 0.5;
        [
            x * angle.cos() - y * angle.sin(),
            x * angle.sin() + y * angle.cos(),
        ]
    }
}

pub struct Workspace {
    layers: Vec<Layer>,
    selected: usize,
    solo: Option<usize>,
    gain: f32,
    space: bool,
    playing: bool,
    immersive: bool,
    glow: f64,
    preset: usize,
    settings: Settings,
    transport: Transport,
    controls: Arc<Controls>,
    audio: Option<AudioDevice>,
    error: Option<String>,
    export_seconds: f64,
    export_message: String,
    export_receiver: Option<Receiver<Result<String, String>>>,
    last_frame: Instant,
    smoke_path: Option<String>,
    smoke_start: Instant,
    smoke_requested: bool,
}

impl Workspace {
    pub fn new(creation: &eframe::CreationContext<'_>, smoke_path: Option<String>) -> Self {
        Self::with_context(&creation.egui_ctx, smoke_path)
    }

    fn with_context(context: &egui::Context, smoke_path: Option<String>) -> Self {
        let mut style = (*context.style_of(egui::Theme::Dark)).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = INK;
        style.visuals.override_text_color = Some(PAPER);
        style.visuals.selection.bg_fill = Color32::from_rgb(47, 58, 76);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(27, 33, 47);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(42, 51, 69);
        style.visuals.widgets.active.bg_fill = Color32::from_rgb(55, 66, 85);
        style.spacing.item_spacing = Vec2::new(10.0, 9.0);
        style.spacing.button_padding = Vec2::new(12.0, 7.0);
        context.set_theme(egui::Theme::Dark);
        context.set_style_of(egui::Theme::Dark, style);
        let mut app = Self {
            layers: Vec::new(),
            selected: 0,
            solo: None,
            gain: 0.2,
            space: true,
            playing: false,
            immersive: false,
            glow: 0.65,
            preset: 0,
            settings: Settings::default(),
            transport: Transport::default(),
            controls: Controls::new(),
            audio: None,
            error: None,
            export_seconds: 20.0,
            export_message: String::new(),
            export_receiver: None,
            last_frame: Instant::now(),
            smoke_path,
            smoke_start: Instant::now(),
            smoke_requested: false,
        };
        app.scene(0);
        app
    }

    fn scene(&mut self, preset: usize) {
        let settings = match preset {
            1 => [
                (82.41, 0.65, 0.0, 1),
                (164.81, 0.48, 30.0, 5),
                (246.94, 0.35, 60.0, 7),
            ],
            2 => [
                (130.81, 0.65, 0.0, 6),
                (196.0, 0.5, 45.0, 3),
                (261.63, 0.35, 90.0, 0),
            ],
            _ => [
                (110.0, 0.65, 0.0, 0),
                (164.81, 0.55, 30.0, 1),
                (220.0, 0.42, 60.0, 2),
            ],
        };
        self.layers = settings
            .iter()
            .enumerate()
            .map(|(i, &(f, a, r, c))| Layer::new(i, f, a, r, COLORS[c]))
            .collect();
        self.selected = 0;
        self.solo = None;
        self.preset = preset;
    }

    fn program(&self) -> Program {
        let mut program = Program {
            settings: self.settings,
            ..Program::default()
        };
        for (i, layer) in self.layers.iter().enumerate() {
            program.voices[i] = layer.pit.voice();
            program.patterns[i] = Pattern::from_grains(&layer.pit.grains, layer.rotation);
            program.voices[i].pan = layer.pan;
            if self.solo.is_some_and(|solo| solo != i) {
                program.voices[i].level = 0.0;
            }
        }
        program
    }

    fn start_audio(&mut self) {
        if self.audio.is_none() || self.controls.errors.load(Ordering::Relaxed) > 0 {
            self.audio = None;
            self.controls.errors.store(0, Ordering::Relaxed);
            self.controls.prepare_transport(self.transport);
            match AudioDevice::start(Arc::clone(&self.controls)) {
                Ok(device) => {
                    self.audio = Some(device);
                    self.error = None;
                }
                Err(error) => {
                    self.error = Some(format!(
                        "Audio unavailable: {error}. Visuals and export still work."
                    ));
                    return;
                }
            }
        }
        self.controls.publish(self.program());
        self.playing = true;
    }

    fn toggle_play(&mut self) {
        if self.playing {
            self.playing = false;
        } else {
            self.start_audio();
        }
    }

    fn export(&mut self, context: &egui::Context) {
        let program = self.program();
        let seconds = self.export_seconds;
        let gain = self.gain as f64;
        let space = self.space;
        let transport = self.transport;
        let (sender, receiver) = std::sync::mpsc::channel();
        self.export_receiver = Some(receiver);
        self.export_message = "Rendering audio…".into();
        let context = context.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<String, Box<dyn std::error::Error>> {
                let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
                fs::create_dir_all("output")?;
                let path = format!("output/sand-world-{stamp}.wav");
                let mut writer = BufWriter::new(File::create(&path)?);
                write_world_at(&mut writer, program, seconds, gain, space, transport)?;
                writer.flush()?;
                Ok(format!("Saved {path}"))
            })()
            .map_err(|e| e.to_string());
            let _ = sender.send(result);
            context.request_repaint();
        });
    }

    fn artwork(&self, mut writer: impl Write) -> std::io::Result<()> {
        writeln!(
            writer,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="1600" viewBox="0 0 1600 1600"><defs><radialGradient id="bg"><stop stop-color="#172032"/><stop offset="1" stop-color="#090c14"/></radialGradient><filter id="glow"><feGaussianBlur stdDeviation="3"/></filter></defs><rect width="1600" height="1600" fill="url(#bg)"/><circle cx="800" cy="800" r="726" fill="none" stroke="#354157"/>"##
        )?;
        for (index, layer) in self.layers.iter().enumerate().filter(|(_, l)| l.visible) {
            let color = format!(
                "#{:02x}{:02x}{:02x}",
                layer.color.r(),
                layer.color.g(),
                layer.color.b()
            );
            for pass in 0..2 {
                if pass == 0 {
                    writeln!(
                        writer,
                        r#"<g fill="{color}" opacity="{}" filter="url(#glow)">"#,
                        self.glow * 0.28
                    )?;
                } else {
                    writeln!(writer, r#"<g fill="{color}" opacity="0.85">"#)?;
                }
                for grain in &layer.pit.grains {
                    let p = layer.point(*grain, self.transport, index);
                    writeln!(
                        writer,
                        r#"<circle cx="{:.2}" cy="{:.2}" r="{}"/>"#,
                        800.0 + p[0] * 1440.0,
                        800.0 + p[1] * 1440.0,
                        if pass == 0 { 3.5 } else { 1.2 }
                    )?;
                }
                writeln!(writer, "</g>")?;
            }
        }
        writeln!(writer, "</svg>")
    }

    fn export_art(&mut self) {
        let result = (|| -> Result<String, Box<dyn std::error::Error>> {
            fs::create_dir_all("output")?;
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
            let path = format!("output/cymatica-{stamp}.svg");
            let mut writer = BufWriter::new(File::create(&path)?);
            self.artwork(&mut writer)?;
            writer.flush()?;
            Ok(format!("Saved {path}"))
        })();
        match result {
            Ok(message) => self.export_message = message,
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("C Y M A T I C A").size(21.0));
                ui.label(
                    RichText::new("A little world of resonance.")
                        .size(12.0)
                        .color(MUTED),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(if self.playing {
                            "Pause sound"
                        } else {
                            "Listen"
                        })
                        .fill(Color32::from_rgb(51, 67, 78)),
                    )
                    .clicked()
                {
                    self.toggle_play();
                }
                if ui.selectable_label(self.immersive, "Immersive").clicked() {
                    self.immersive = !self.immersive;
                }
                if ui.button("Save artwork").clicked() {
                    self.export_art();
                }
                ui.checkbox(&mut self.space, "Echo");
                ui.add(
                    egui::Slider::new(&mut self.gain, 0.0..=0.3)
                        .text("Output")
                        .show_value(false),
                );
            });
        });
    }

    fn music_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("MOOD").size(10.0).color(MUTED));
            for (mood, label) in [(Mood::Floating, "Floating"), (Mood::Warm, "Warm"), (Mood::Dark, "Dark")] {
                ui.selectable_value(&mut self.settings.mood, mood, label);
            }
            ui.separator();
            ui.add(egui::Slider::new(&mut self.settings.pace, 30.0..=120.0).text("Pace").suffix(" bpm").integer());
            ui.separator();
            ui.add(egui::Slider::new(&mut self.settings.evolution, 0.0..=1.0).text("Evolution").show_value(false))
                .on_hover_text("Slowly change harmony, motifs, register, layer swells, and plate rotation. Zero holds the current musical landscape.");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("{}  ·  PHRASE {:02}", if self.settings.evolution < 0.001 { "HOLDING" } else { "EVOLVING" }, (self.transport.evolved / 32.0).floor() as u64 + 1)).size(10.0).color(COLORS[1]));
            });
        });
    }

    fn canvas(&self, ui: &mut egui::Ui) {
        let size = ui.available_size();
        let (outer, _) = ui.allocate_exact_size(size, Sense::hover());
        let side = (outer.width().min(outer.height()) - 30.0).max(100.0);
        let center = outer.center();
        let painter = ui.painter_at(outer);
        for i in (0..24).rev() {
            let t = i as f32 / 23.0;
            painter.circle_filled(
                center,
                side * (0.5 + t * 0.13),
                Color32::from_rgba_unmultiplied(44, 62, 85, (2.0 + (1.0 - t) * 2.0) as u8),
            );
        }
        painter.circle_filled(center, side * 0.5, Color32::from_rgb(11, 16, 26));
        for i in 0..120 {
            let angle = i as f32 / 120.0 * std::f32::consts::TAU;
            let dir = Vec2::angled(angle);
            painter.line_segment(
                [
                    center + dir * (side * 0.503),
                    center + dir * (side * if i % 5 == 0 { 0.516 } else { 0.509 }),
                ],
                Stroke::new(0.7, Color32::from_rgb(51, 63, 81)),
            );
        }
        for scale in [0.5, 0.488, 0.25] {
            painter.circle_stroke(
                center,
                side * scale,
                Stroke::new(0.6, Color32::from_rgb(35, 46, 63)),
            );
        }
        for (index, layer) in self.layers.iter().enumerate().filter(|(_, l)| l.visible) {
            for (i, grain) in layer.pit.grains.iter().enumerate() {
                let p = layer.point(*grain, self.transport, index);
                let point = center + Vec2::new(p[0] as f32, p[1] as f32) * side;
                let c = layer.color;
                let turn = (p[1].atan2(p[0]) / std::f64::consts::TAU + 0.25).rem_euclid(1.0);
                let difference =
                    (turn - music::scan_turn(self.transport, index) + 0.5).rem_euclid(1.0) - 0.5;
                if difference.abs() < 0.018 {
                    painter.circle_filled(
                        point,
                        2.0,
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 210),
                    );
                }
                if self.glow > 0.01 {
                    let strength = (self.glow * 0.055) as f32;
                    let glow = Color32::from_rgba_premultiplied(
                        (c.r() as f32 * strength) as u8,
                        (c.g() as f32 * strength) as u8,
                        (c.b() as f32 * strength) as u8,
                        0,
                    );
                    painter.circle_filled(point, 3.0 + self.glow as f32 * 2.0, glow);
                }
                painter.circle_filled(
                    point,
                    0.55 + (i % 5) as f32 * 0.13,
                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 140 + (i % 110) as u8),
                );
            }
        }
        for (index, layer) in self.layers.iter().enumerate().filter(|(_, l)| l.visible) {
            let angle = (music::scan_turn(self.transport, index) * std::f64::consts::TAU
                - std::f64::consts::FRAC_PI_2) as f32;
            let direction = Vec2::angled(angle);
            let color = layer.color;
            let alpha = if layer.pit.muted || self.solo.is_some_and(|s| s != index) {
                22
            } else {
                65
            };
            painter.line_segment(
                [center, center + direction * side * 0.48],
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
                ),
            );
            painter.circle_filled(
                center + direction * side * (0.5 + index as f32 * 0.004),
                3.0,
                color,
            );
        }
        painter.circle_filled(center, 2.0, Color32::from_rgb(112, 126, 143));
        painter.text(
            outer.left_top() + Vec2::new(6.0, 12.0),
            egui::Align2::LEFT_TOP,
            "R E S O N A N C E   F I E L D",
            egui::FontId::proportional(10.0),
            MUTED,
        );
        painter.text(
            outer.left_bottom() + Vec2::new(6.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            format!(
                "{:02} PLATES  /  {:05} GRAINS",
                self.layers.iter().filter(|l| l.visible).count(),
                self.layers
                    .iter()
                    .filter(|l| l.visible)
                    .map(|l| l.pit.grains.len())
                    .sum::<usize>()
            ),
            egui::FontId::monospace(10.0),
            MUTED,
        );
        if self
            .layers
            .iter()
            .filter(|l| l.visible)
            .all(|l| l.pit.grains.is_empty())
        {
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                "Turn up the sand. Watch a world appear.",
                egui::FontId::proportional(15.0),
                MUTED,
            );
        }
    }

    fn instrument(&mut self, ui: &mut egui::Ui) {
        let selected = self.selected;
        let layer = &mut self.layers[selected];
        let color = layer.color;
        ui.label(
            RichText::new(format!("PLATE {:02}   /   SHAPE & SOUND", selected + 1))
                .color(color)
                .size(11.0),
        );
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut layer.name)
                .font(egui::TextStyle::Heading)
                .frame(egui::Frame::NONE)
                .desired_width(270.0),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            dial(
                ui,
                "FREQUENCY",
                &mut layer.pit.frequency,
                40.0..=880.0,
                true,
                "Hz",
                color,
            );
            let mut amount = layer.pit.amount() * 100.0;
            if dial(ui, "SAND", &mut amount, 0.0..=100.0, false, "%", color) {
                layer.pit.set_amount(amount / 100.0);
            }
        });
        ui.label(
            RichText::new(
                "Frequency shapes the motif. Sand sets its voice. Rotation shifts the phrase.",
            )
            .size(11.0)
            .color(MUTED),
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            dial(
                ui,
                "ROTATION",
                &mut layer.rotation,
                0.0..=360.0,
                false,
                "°",
                color,
            );
            dial(ui, "STEREO", &mut layer.pan, -1.0..=1.0, false, "", color);
        });
        ui.add_space(6.0);
        ui.label(RichText::new("PIGMENT").size(10.0).color(MUTED));
        ui.horizontal(|ui| {
            for c in COLORS {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                ui.painter().circle_filled(rect.center(), 7.0, c);
                if c == layer.color {
                    ui.painter()
                        .circle_stroke(rect.center(), 10.0, Stroke::new(1.0, PAPER));
                }
                if response.clicked() {
                    layer.color = c;
                }
            }
        });
        ui.add_space(12.0);
        ui.separator();
        ui.label(RichText::new("ATMOSPHERE").size(10.0).color(MUTED));
        ui.add(
            egui::Slider::new(&mut self.glow, 0.0..=1.0)
                .text("Glow")
                .show_value(false),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui
                .button("Resettle sand")
                .on_hover_text("Redistribute this plate's sand and let a new pattern emerge")
                .clicked()
            {
                let amount = self.layers[selected].pit.amount();
                self.layers[selected].pit.clear();
                self.layers[selected].pit.set_amount(amount);
            }
            if ui.button("Remove plate").clicked() && self.layers.len() > 1 {
                self.remove(selected);
            }
        });
        ui.add_space(10.0);
        ui.separator();
        ui.horizontal(|ui| {
            let audible = self.program().voices.iter().any(|v| v.level > 0.0);
            if ui
                .add_enabled(
                    audible && self.export_receiver.is_none(),
                    egui::Button::new("Export audio"),
                )
                .clicked()
            {
                self.export(ui.ctx());
            }
            ui.add(
                egui::DragValue::new(&mut self.export_seconds)
                    .range(5.0..=120.0)
                    .suffix(" sec"),
            );
        });
    }

    fn remove(&mut self, index: usize) {
        self.layers.remove(index);
        self.selected = self
            .selected
            .saturating_sub(usize::from(self.selected >= index))
            .min(self.layers.len() - 1);
        self.solo = self.solo.and_then(|s| {
            if s == index {
                None
            } else {
                Some(s - usize::from(s > index))
            }
        });
    }

    fn layers(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("COMPOSITION").size(10.0).color(MUTED));
            for (i, label) in ["Bloom", "Tidal", "Ember"].iter().enumerate() {
                if ui
                    .selectable_label(self.preset == i, *label)
                    .on_hover_text("Replace the composition with this starting scene")
                    .clicked()
                {
                    self.scene(i);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(
                        self.layers.len() < MAX_LAYERS,
                        egui::Button::new("+ Add plate"),
                    )
                    .clicked()
                {
                    let i = self.layers.len();
                    self.layers.push(Layer::new(
                        i,
                        110.0 + i as f64 * 55.0,
                        0.5,
                        i as f64 * 20.0,
                        COLORS[i],
                    ));
                    self.selected = i;
                }
                ui.label(
                    RichText::new("Overlaid in light. Layered in sound.")
                        .size(11.0)
                        .color(MUTED),
                );
            });
        });
        let width = ((ui.available_width() - 10.0 * 5.0) / 6.0).max(145.0);
        egui::ScrollArea::horizontal()
            .max_height(115.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, layer) in self.layers.iter_mut().enumerate() {
                        egui::Frame::new()
                            .fill(PANEL)
                            .stroke(Stroke::new(
                                1.0,
                                if self.selected == i {
                                    layer.color.gamma_multiply(0.65)
                                } else {
                                    Color32::from_rgb(32, 39, 55)
                                },
                            ))
                            .corner_radius(10.0)
                            .inner_margin(10.0)
                            .show(ui, |ui| {
                                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                    ui.set_width(width - 20.0);
                                    if ui
                                        .selectable_label(
                                            self.selected == i,
                                            RichText::new(&layer.name).color(layer.color),
                                        )
                                        .clicked()
                                    {
                                        self.selected = i;
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "{:.1} Hz   ·   {:.0}% sand",
                                            layer.pit.frequency,
                                            layer.pit.amount() * 100.0
                                        ))
                                        .size(10.0)
                                        .color(MUTED),
                                    );
                                    ui.horizontal(|ui| {
                                        if ui
                                            .selectable_label(layer.pit.muted, "M")
                                            .on_hover_text("Mute audio")
                                            .clicked()
                                        {
                                            layer.pit.muted = !layer.pit.muted;
                                        }
                                        if ui
                                            .selectable_label(self.solo == Some(i), "S")
                                            .on_hover_text("Solo audio")
                                            .clicked()
                                        {
                                            self.solo =
                                                if self.solo == Some(i) { None } else { Some(i) };
                                        }
                                        if ui
                                            .selectable_label(
                                                !layer.visible,
                                                if layer.visible { "Hide" } else { "Show" },
                                            )
                                            .on_hover_text("Toggle the visual overlay")
                                            .clicked()
                                        {
                                            layer.visible = !layer.visible;
                                        }
                                    });
                                });
                            });
                    }
                });
            });
    }

    fn smoke(&mut self, context: &egui::Context) {
        if let Some(path) = &self.smoke_path {
            if self.smoke_start.elapsed() > Duration::from_secs(20) {
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if self.smoke_start.elapsed() > Duration::from_millis(900) && !self.smoke_requested {
                self.smoke_requested = true;
                let path = path.clone();
                let callback_context = context.clone();
                context.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |image| {
                        let result = (|| -> std::io::Result<()> {
                            if let Some(parent) = std::path::Path::new(&path).parent() {
                                fs::create_dir_all(parent)?;
                            }
                            let mut writer = BufWriter::new(File::create(&path)?);
                            writeln!(
                                writer,
                                "P6\n{} {}\n255",
                                image.resolution()[0],
                                image.resolution()[1]
                            )?;
                            for color in image.pixels() {
                                writer.write_all(&[color.r(), color.g(), color.b()])?;
                            }
                            writer.flush()
                        })();
                        match result {
                            Ok(()) => println!("Live UI smoke screenshot saved to {path}"),
                            Err(error) => eprintln!("Screenshot failed: {error}"),
                        }
                        callback_context.send_viewport_cmd(egui::ViewportCommand::Close);
                    }),
                ));
            }
        }
    }
}

impl eframe::App for Workspace {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f64().clamp(0.001, 0.05);
        self.last_frame = now;
        if context.input(|i| i.key_pressed(egui::Key::Space))
            && !context.egui_wants_keyboard_input()
        {
            self.toggle_play();
        }
        if context.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.immersive = false;
        }
        for layer in &mut self.layers {
            layer.pit.step(dt);
        }
        if self.audio.is_some() {
            if let Some(position) = self.controls.transport() {
                self.transport = position;
            }
        } else {
            self.transport.advance(dt, self.settings);
        }
        if let Some(receiver) = &self.export_receiver {
            if let Ok(result) = receiver.try_recv() {
                match result {
                    Ok(message) => self.export_message = message,
                    Err(error) => self.error = Some(error),
                }
                self.export_receiver = None;
            }
        }
        if self.controls.errors.load(Ordering::Relaxed) > 0 {
            self.playing = false;
            self.error = Some("Audio stopped. Press Listen to reconnect.".into());
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(INK).inner_margin(22.0))
            .show(ui, |ui| {
                self.header(ui);
                ui.add_space(12.0);
                self.music_controls(ui);
                ui.add_space(10.0);
                let height =
                    (ui.available_height() - if self.immersive { 28.0 } else { 186.0 }).max(280.0);
                ui.allocate_ui(Vec2::new(ui.available_width(), height), |ui| {
                    ui.horizontal_top(|ui| {
                        let width = (ui.available_width()
                            - if self.immersive { 0.0 } else { 326.0 })
                        .max(280.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                self.canvas(ui);
                            },
                        );
                        if !self.immersive {
                            egui::Frame::new()
                                .fill(PANEL)
                                .corner_radius(14.0)
                                .inner_margin(16.0)
                                .show(ui, |ui| {
                                    ui.with_layout(
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_width(280.0);
                                            egui::ScrollArea::vertical()
                                                .max_height(height - 32.0)
                                                .show(ui, |ui| {
                                                    self.instrument(ui);
                                                });
                                        },
                                    );
                                });
                        }
                    });
                });
                if !self.immersive {
                    ui.add_space(12.0);
                    self.layers(ui);
                }
                if !self.export_message.is_empty() {
                    ui.label(
                        RichText::new(&self.export_message)
                            .size(10.0)
                            .color(COLORS[1]),
                    );
                }
                if let Some(error) = &self.error {
                    ui.colored_label(COLORS[3], error);
                }
            });
        self.controls.publish(self.program());
        self.controls.playing.store(self.playing, Ordering::Relaxed);
        self.controls
            .gain
            .store(self.gain.to_bits(), Ordering::Relaxed);
        self.controls.space.store(self.space, Ordering::Relaxed);
        self.smoke(&context);
        context.request_repaint_after(Duration::from_millis(16));
    }
}

fn dial(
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
    let (rect, response) = ui.allocate_exact_size(Vec2::new(132.0, 130.0), Sense::click_and_drag());
    let mut normalized = if logarithmic {
        (*value / start).ln() / (end / start).ln()
    } else {
        (*value - start) / (end - start)
    };
    let shift = ui.input(|i| i.modifiers.shift);
    let sensitivity = if shift { 0.0007 } else { 0.004 };
    if response.dragged() {
        normalized += (response.drag_delta().x - response.drag_delta().y) as f64 * sensitivity;
    }
    if response.hovered() {
        normalized += ui.input(|i| i.smooth_scroll_delta.y) as f64 * 0.001;
    }
    if response.double_clicked() {
        normalized = 0.5;
    }
    normalized = normalized.clamp(0.0, 1.0);
    *value = if logarithmic {
        start * (end / start).powf(normalized)
    } else {
        start + normalized * (end - start)
    };
    let center = rect.center() - Vec2::new(0.0, 10.0);
    let painter = ui.painter_at(rect);
    let radius = 42.0;
    for i in (0..4).rev() {
        painter.circle_filled(
            center,
            radius + i as f32 * 3.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 4),
        );
    }
    painter.circle_filled(center, radius - 5.0, Color32::from_rgb(25, 31, 44));
    painter.circle_stroke(
        center,
        radius - 5.0,
        Stroke::new(1.0, Color32::from_rgb(50, 59, 77)),
    );
    for i in 0..=36 {
        let angle = std::f32::consts::PI * 0.75 + i as f32 / 36.0 * std::f32::consts::PI * 1.5;
        let dir = Vec2::angled(angle);
        painter.line_segment(
            [center + dir * radius, center + dir * (radius + 3.5)],
            Stroke::new(
                1.5,
                if i as f64 / 36.0 <= normalized {
                    color
                } else {
                    Color32::from_rgb(49, 58, 74)
                },
            ),
        );
    }
    let angle = std::f32::consts::PI * 0.75 + normalized as f32 * std::f32::consts::PI * 1.5;
    painter.circle_filled(center + Vec2::angled(angle) * 29.0, 2.0, color);
    let number = if unit == "Hz" {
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
        center,
        egui::Align2::CENTER_CENTER,
        number,
        egui::FontId::proportional(20.0),
        PAPER,
    );
    painter.text(
        Pos2::new(center.x, rect.bottom() - 2.0),
        egui::Align2::CENTER_BOTTOM,
        label,
        egui::FontId::proportional(9.0),
        MUTED,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Slider,
            true,
            format!("{label}: {value:.1} {unit}"),
        )
    });
    response.on_hover_text(
        "Drag up or right to increase. Hold Shift for fine control. Double-click to center.",
    );
    (*value - original).abs() > 1e-9
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selecting_and_hiding_plates_preserves_audio_and_solo_masks_layers() {
        let context = egui::Context::default();
        let mut app = Workspace::with_context(&context, None);
        let before = app.program();
        app.selected = 1;
        app.layers[0].visible = false;
        assert_eq!(before.voices, app.program().voices);
        app.solo = Some(1);
        assert_eq!(app.program().voices[0].level, 0.0);
        assert!(app.program().voices[1].level > 0.0);
        app.layers[1].pit.muted = true;
        assert!(app.program().voices.iter().all(|v| v.level == 0.0));
    }

    #[test]
    fn artwork_includes_all_visible_plates_and_omits_hidden_ones() {
        let context = egui::Context::default();
        let mut app = Workspace::with_context(&context, None);
        let mut all = Vec::new();
        app.artwork(&mut all).unwrap();
        let all = String::from_utf8(all).unwrap();
        assert!(all.starts_with("<svg"));
        let count = all.matches("<circle").count();
        let hidden_grains = app.layers[1].pit.grains.len();
        app.layers[1].visible = false;
        let mut hidden = Vec::new();
        app.artwork(&mut hidden).unwrap();
        assert_eq!(
            String::from_utf8(hidden)
                .unwrap()
                .matches("<circle")
                .count(),
            count - hidden_grains * 2
        );
        app.selected = 2;
        app.solo = Some(2);
        app.remove(1);
        assert_eq!(app.selected, 1);
        assert_eq!(app.solo, Some(1));
    }

    #[test]
    fn sand_dial_pointer_drag_changes_amount_without_touching_the_canvas() {
        let context = egui::Context::default();
        let mut amount = 40.0;
        let input = |events| egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(400.0, 300.0),
            )),
            events,
            ..Default::default()
        };
        let pointer = Pos2::new(65.0, 60.0);
        for events in [
            vec![egui::Event::PointerMoved(pointer)],
            vec![egui::Event::PointerButton {
                pos: pointer,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            }],
            vec![egui::Event::PointerMoved(pointer - Vec2::new(0.0, 35.0))],
        ] {
            let mut output = context.run_ui(input(events), |ui| {
                dial(ui, "SAND", &mut amount, 0.0..=100.0, false, "%", COLORS[0]);
            });
            output.textures_delta.clear();
        }
        assert!(amount > 45.0);
        let mut pit = Pit::new(42);
        pit.set_amount(amount / 100.0);
        assert!(pit.voice().level > 0.0);
        assert_eq!(
            pit.grains.len(),
            (amount / 100.0 * cymatica::sand::MAX_GRAINS as f64).round() as usize
        );
    }
}
