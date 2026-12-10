use super::audio_device::{AudioDevice, Controls};
use super::skin::{self, ACCENT, INK, LINE, MUTED, PANEL, PAPER, caption, chip, dial};
use cymatica::music::{self, Instrument, Mood, Pattern, Settings, Transport};
use cymatica::sand::{MAX_LAYERS, NOTES_PER_LAYER, Pit, Program, Pulse, Synth, write_world_at};
use cymatica::world::{Plate as SavedPlate, World};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::{Arc, atomic::Ordering, mpsc::Receiver};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

#[derive(Clone)]
struct Layer {
    pit: Pit,
    name: String,
    color: Color32,
    rotation: f64,
    pan: f64,
    visible: bool,
    instrument: Instrument,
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
            instrument: Instrument::ALL[index % 4],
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

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum EditorTab {
    #[default]
    Sound,
    Appearance,
}

struct UndoState {
    layers: Vec<Layer>,
    selected: usize,
    solo: Option<usize>,
    preset: usize,
}

pub struct Workspace {
    layers: Vec<Layer>,
    selected: usize,
    solo: Option<usize>,
    editor_tab: EditorTab,
    hovered_layer: Option<usize>,
    undo_state: Option<UndoState>,
    last_evolution: f64,
    gain: f32,
    space: bool,
    playing: bool,
    immersive: bool,
    glow: f64,
    preset: usize,
    settings: Settings,
    transport: Transport,
    pulses: [[Pulse; NOTES_PER_LAYER]; MAX_LAYERS],
    world_name: String,
    preview_running: bool,
    controls: Arc<Controls>,
    audio: Option<AudioDevice>,
    error: Option<String>,
    export_seconds: f64,
    export_message: String,
    export_receiver: Option<Receiver<Result<String, String>>>,
    last_frame: Instant,
    smoke_path: Option<String>,
    smoke_synth: Option<Synth>,
    smoke_start: Instant,
    smoke_requested: bool,
}

impl Workspace {
    pub fn new(creation: &eframe::CreationContext<'_>, smoke_path: Option<String>) -> Self {
        Self::with_context(&creation.egui_ctx, smoke_path)
    }

    fn with_context(context: &egui::Context, smoke_path: Option<String>) -> Self {
        skin::apply(context);
        let mut app = Self {
            layers: Vec::new(),
            selected: 0,
            solo: None,
            editor_tab: EditorTab::Sound,
            hovered_layer: None,
            undo_state: None,
            last_evolution: 0.55,
            gain: 0.2,
            space: true,
            playing: false,
            immersive: false,
            glow: 0.65,
            preset: 0,
            settings: Settings::default(),
            transport: Transport::default(),
            pulses: [[Pulse::default(); NOTES_PER_LAYER]; MAX_LAYERS],
            world_name: "Untitled world".into(),
            preview_running: true,
            controls: Controls::new(),
            audio: None,
            error: None,
            export_seconds: 20.0,
            export_message: String::new(),
            export_receiver: None,
            last_frame: Instant::now(),
            smoke_path,
            smoke_synth: None,
            smoke_start: Instant::now(),
            smoke_requested: false,
        };
        app.scene(0);
        if app.smoke_path.is_some() {
            let mut synth = Synth::new(48000).unwrap();
            synth
                .seek(Transport {
                    beat: 80.0,
                    evolved: 80.0,
                })
                .unwrap();
            app.smoke_synth = Some(synth);
            if std::env::args().any(|arg| arg == "--smoke-six") {
                while app.layers.len() < MAX_LAYERS {
                    app.add_plate();
                }
                app.selected = 0;
                app.undo_state = None;
            }
            if std::env::args().any(|arg| arg == "--smoke-look") {
                app.editor_tab = EditorTab::Appearance;
            }
            if std::env::args().any(|arg| arg == "--smoke-focus") {
                app.immersive = true;
            }
        }
        app
    }

    fn scene(&mut self, preset: usize) {
        if !self.layers.is_empty() {
            self.remember_edit();
        }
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
        self.preview_running = true;
    }

    fn program(&self) -> Program {
        let mut program = Program {
            settings: self.settings,
            solo: self.solo,
            ..Program::default()
        };
        for (i, layer) in self.layers.iter().enumerate() {
            program.voices[i] = layer.pit.voice();
            program.instruments[i] = layer.instrument;
            program.patterns[i] = Pattern::from_grains(&layer.pit.grains, layer.rotation);
            program.voices[i].pan = layer.pan;
            if self.solo.is_some_and(|solo| solo != i) {
                program.voices[i].level = 0.0;
            }
        }
        program
    }

    fn saved_world(&self) -> World {
        World {
            name: self.world_name.trim().to_string(),
            plates: self
                .layers
                .iter()
                .map(|layer| SavedPlate {
                    name: layer.name.clone(),
                    pit: layer.pit.clone(),
                    color: [layer.color.r(), layer.color.g(), layer.color.b()],
                    rotation: layer.rotation,
                    pan: layer.pan,
                    visible: layer.visible,
                    instrument: layer.instrument,
                })
                .collect(),
            settings: self.settings,
            transport: self.transport,
            gain: self.gain as f64,
            glow: self.glow,
            echo: self.space,
            selected: self.selected,
            solo: self.solo,
        }
    }

    fn save_world(&mut self) {
        let result = (|| -> Result<String, Box<dyn std::error::Error>> {
            let world = self.saved_world();
            world.validate()?;
            fs::create_dir_all("output/worlds")?;
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
            let mut slug = self
                .world_name
                .chars()
                .filter(|c| {
                    c.is_alphanumeric()
                        || *c == ' '
                        || *c == '-'
                        || (!c.is_ascii() && !c.is_control())
                })
                .take(48)
                .collect::<String>()
                .replace(' ', "_");
            if slug.is_empty() {
                slug = "world".into();
            }
            let path = format!("output/worlds/world-{stamp}-{slug}.cym");
            let mut writer = BufWriter::new(File::create_new(&path)?);
            world.write(&mut writer)?;
            writer.flush()?;
            Ok(format!("Saved world: {}", world.name))
        })();
        match result {
            Ok(message) => {
                self.export_message = message;
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn restore_world(&mut self, world: World) -> Result<(), String> {
        world.validate().map_err(|e| e.to_string())?;
        self.controls.playing.store(false, Ordering::Relaxed);
        self.audio = None;
        self.playing = false;
        self.controls = Controls::new();
        self.settings = world.settings;
        self.transport = world.transport;
        self.controls.prepare_transport(self.transport);
        self.gain = world.gain as f32;
        self.glow = world.glow;
        self.space = world.echo;
        self.selected = world.selected;
        self.solo = world.solo;
        self.world_name = world.name;
        self.layers = world
            .plates
            .into_iter()
            .map(|plate| Layer {
                pit: plate.pit,
                name: plate.name,
                color: Color32::from_rgb(plate.color[0], plate.color[1], plate.color[2]),
                rotation: plate.rotation,
                pan: plate.pan,
                visible: plate.visible,
                instrument: plate.instrument,
            })
            .collect();
        self.preset = usize::MAX;
        self.preview_running = false;
        self.pulses = [[Pulse::default(); NOTES_PER_LAYER]; MAX_LAYERS];
        self.undo_state = None;
        self.hovered_layer = None;
        self.error = None;
        Ok(())
    }

    fn load_world(&mut self, path: &Path) {
        let result = File::open(path)
            .and_then(World::read)
            .map_err(|e| e.to_string())
            .and_then(|world| self.restore_world(world));
        match result {
            Ok(()) => {
                self.export_message =
                    format!("Loaded {} · press Listen to continue", self.world_name)
            }
            Err(error) => self.error = Some(format!("Could not load world: {error}")),
        }
    }

    fn worlds_menu(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("YOUR WORLDS").size(10.0).color(MUTED));
        ui.add(
            egui::TextEdit::singleline(&mut self.world_name)
                .desired_width(235.0)
                .char_limit(48)
                .hint_text("Name this world"),
        );
        if ui
            .add_enabled(
                !self.world_name.trim().is_empty(),
                egui::Button::new("Save a new snapshot"),
            )
            .clicked()
        {
            self.save_world();
            ui.close();
        }
        ui.separator();
        let mut paths = fs::read_dir("output/worlds")
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "cym"))
            .collect::<Vec<_>>();
        paths.sort_by(|a, b| b.cmp(a));
        if paths.is_empty() {
            ui.label(
                RichText::new("Saved worlds will appear here.")
                    .small()
                    .color(MUTED),
            );
        }
        let mut selected = None;
        egui::ScrollArea::vertical()
            .max_height(270.0)
            .show(ui, |ui| {
                for (i, path) in paths.iter().take(100).enumerate() {
                    let filename = path.file_stem().unwrap_or_default().to_string_lossy();
                    let label = filename
                        .splitn(3, '-')
                        .nth(2)
                        .unwrap_or(&filename)
                        .replace('_', " ");
                    if ui
                        .button(format!(
                            "{}{}",
                            label,
                            if i == 0 { " · latest" } else { "" }
                        ))
                        .on_hover_text(path.display().to_string())
                        .clicked()
                    {
                        selected = Some(path.clone());
                    }
                }
            });
        if let Some(path) = selected {
            self.load_world(&path);
            ui.close();
        }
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
            let (mark, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
            skin::logo(ui.painter(), mark.center(), 16.0, ACCENT);
            ui.vertical(|ui| {
                ui.label(RichText::new("C Y M A T I C A").size(14.0).strong());
                ui.label(RichText::new("Worlds from sand").size(11.0).color(MUTED));
            });
            if ui.available_width() > 900.0 {
                ui.add_space(22.0);
                ui.label(RichText::new(&self.world_name).size(12.0).color(MUTED));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let play = ui.add_sized(
                    Vec2::new(106.0, 36.0),
                    egui::Button::new(
                        RichText::new(if self.playing {
                            "    Pause"
                        } else {
                            "    Listen"
                        })
                        .size(13.0)
                        .strong()
                        .color(INK),
                    )
                    .fill(ACCENT)
                    .stroke(Stroke::NONE)
                    .corner_radius(8.0),
                );
                let center = Pos2::new(play.rect.left() + 20.0, play.rect.center().y);
                if self.playing {
                    for dx in [-3.0, 3.0] {
                        ui.painter().line_segment(
                            [center + Vec2::new(dx, -5.0), center + Vec2::new(dx, 5.0)],
                            Stroke::new(2.0, INK),
                        );
                    }
                } else {
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![
                            center + Vec2::new(-3.0, -5.0),
                            center + Vec2::new(-3.0, 5.0),
                            center + Vec2::new(5.0, 0.0),
                        ],
                        INK,
                        Stroke::NONE,
                    ));
                }
                if play.on_hover_text("Listen / pause · Space").clicked() {
                    self.toggle_play();
                }
                if chip(ui, "Focus", self.immersive, ACCENT)
                    .on_hover_text(
                        "Give the artwork the whole workspace · F
Escape returns to the controls",
                    )
                    .clicked()
                {
                    self.immersive = !self.immersive;
                    self.hovered_layer = None;
                }
                ui.menu_button("Export", |ui| {
                    ui.set_min_width(225.0);
                    caption(ui, "TAKE A LITTLE WORLD WITH YOU");
                    if ui.button("Save artwork · SVG").clicked() {
                        self.export_art();
                        ui.close();
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        caption(ui, "Audio length");
                        ui.add(
                            egui::DragValue::new(&mut self.export_seconds)
                                .range(5.0..=120.0)
                                .suffix(" sec"),
                        );
                    });
                    if ui
                        .add_enabled(
                            self.export_receiver.is_none()
                                && self.program().voices.iter().any(|v| v.level > 0.0),
                            egui::Button::new("Render soundscape · WAV"),
                        )
                        .clicked()
                    {
                        self.export(ui.ctx());
                        ui.close();
                    }
                });
                ui.menu_button("Worlds", |ui| self.worlds_menu(ui));
                ui.menu_button("?", |ui| {
                    caption(ui, "A SMALL GUIDE");
                    ui.label("Choose a plate. Tune its frequency and sand.");
                    ui.label("Sound chooses its voice. Appearance shapes its light.");
                    ui.separator();
                    for (key, action) in [
                        ("Space", "Listen / pause"),
                        ("F / Esc", "Enter / leave focus"),
                        ("1–6", "Select a plate"),
                        ("M / S", "Mute / solo selected plate"),
                        ("Cmd/Ctrl+S", "Save a world snapshot"),
                        ("Cmd/Ctrl+Z", "Undo the last plate action"),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(key).monospace().color(ACCENT));
                            ui.label(action);
                        });
                    }
                    ui.separator();
                    ui.label("Dials: drag, scroll, or use arrow keys.");
                    ui.label("Shift adjusts finely. Right-click enters a value.");
                });
            });
        });
    }

    fn music_controls(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(10.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                let compact = ui.available_width() < 1100.0;
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(if compact { 226.0 } else { 248.0 }, 45.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            caption(ui, "THE FEELING");
                            ui.horizontal(|ui| {
                                for (mood, label) in [
                                    (Mood::Floating, "Floating"),
                                    (Mood::Warm, "Warm"),
                                    (Mood::Dark, "Dark"),
                                ] {
                                    if chip(ui, label, self.settings.mood == mood, ACCENT).clicked()
                                    {
                                        self.settings.mood = mood;
                                    }
                                }
                            });
                        },
                    );
                    ui.separator();
                    ui.allocate_ui_with_layout(
                        Vec2::new(172.0, 45.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            caption(ui, "PACE");
                            ui.horizontal(|ui| {
                                ui.spacing_mut().slider_width = 80.0;
                                ui.add(
                                    egui::Slider::new(&mut self.settings.pace, 30.0..=120.0)
                                        .show_value(false)
                                        .integer(),
                                )
                                .on_hover_text("How quickly the playheads travel");
                                ui.add(
                                    egui::DragValue::new(&mut self.settings.pace)
                                        .range(30.0..=120.0)
                                        .suffix(" bpm")
                                        .speed(0.5),
                                );
                            });
                        },
                    );
                    ui.separator();
                    ui.allocate_ui_with_layout(
                        Vec2::new(if compact { 184.0 } else { 210.0 }, 45.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            caption(ui, "EVOLUTION");
                            ui.horizontal(|ui| {
                                ui.spacing_mut().slider_width = if compact { 76.0 } else { 100.0 };
                                ui.add(
                                    egui::Slider::new(&mut self.settings.evolution, 0.0..=1.0)
                                        .show_value(false),
                                )
                                .on_hover_text(
                                    "Let harmony, phrasing, and the artwork gradually change",
                                );
                                if self.settings.evolution > 0.001 {
                                    self.last_evolution = self.settings.evolution;
                                }
                                ui.label(
                                    RichText::new(format!(
                                        "{:.0}%",
                                        self.settings.evolution * 100.0
                                    ))
                                    .monospace()
                                    .size(10.0)
                                    .color(MUTED),
                                );
                                if chip(ui, "Hold", self.settings.evolution < 0.001, ACCENT)
                                    .on_hover_text(
                                        "Hold this musical landscape. The playheads keep moving.",
                                    )
                                    .clicked()
                                {
                                    self.settings.evolution = if self.settings.evolution < 0.001 {
                                        self.last_evolution.max(0.01)
                                    } else {
                                        0.0
                                    };
                                }
                            });
                        },
                    );
                    ui.separator();
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width().max(135.0), 45.0),
                        Sense::hover(),
                    );
                    let painter = ui.painter_at(rect);
                    let t = self.transport.evolved.rem_euclid(144.0);
                    let starts = [0.0, 24.0, 56.0, 96.0, 120.0, 144.0];
                    let stage = starts[..5]
                        .iter()
                        .rposition(|&start| t >= start)
                        .unwrap_or(0);
                    painter.text(
                        rect.left_top(),
                        egui::Align2::LEFT_TOP,
                        "THE JOURNEY",
                        egui::FontId::proportional(10.0),
                        MUTED,
                    );
                    painter.text(
                        rect.left_top() + Vec2::new(0.0, 15.0),
                        egui::Align2::LEFT_TOP,
                        music::section(self.transport),
                        egui::FontId::proportional(16.0),
                        PAPER,
                    );
                    painter.text(
                        rect.right_top() + Vec2::new(0.0, 19.0),
                        egui::Align2::RIGHT_TOP,
                        if self.settings.evolution < 0.001 {
                            "Holding"
                        } else {
                            "Unfolding"
                        },
                        egui::FontId::proportional(10.0),
                        ACCENT,
                    );
                    let width = (rect.width() - 16.0) / 5.0;
                    for i in 0..5 {
                        let rail = Rect::from_min_size(
                            rect.left_bottom() + Vec2::new(i as f32 * (width + 4.0), -3.0),
                            Vec2::new(width, 2.0),
                        );
                        painter.rect_filled(
                            rail,
                            1.0,
                            if i < stage {
                                ACCENT.gamma_multiply(0.4)
                            } else {
                                LINE
                            },
                        );
                        if i == stage {
                            painter.rect_filled(
                                Rect::from_min_size(
                                    rail.min,
                                    Vec2::new(
                                        width
                                            * ((t - starts[i]) / (starts[i + 1] - starts[i]))
                                                as f32,
                                        2.0,
                                    ),
                                ),
                                1.0,
                                ACCENT,
                            );
                        }
                    }
                });
            });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::new(6.0, 20.0), Sense::hover());
            ui.painter().circle_filled(
                dot.center(),
                2.5,
                if self.error.is_some() {
                    COLORS[3]
                } else if self.playing {
                    ACCENT
                } else {
                    MUTED
                },
            );
            let status = if let Some(error) = &self.error {
                error.as_str()
            } else if !self.export_message.is_empty() {
                &self.export_message
            } else if self.playing {
                "Listening · let your world unfold"
            } else if self.audio.is_some() {
                "Paused · Space to continue"
            } else {
                "Silent preview · Space to listen"
            };
            ui.allocate_ui_with_layout(
                Vec2::new((ui.available_width() - 350.0).max(160.0), 20.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(status).size(11.0).color(MUTED)).truncate(),
                    )
                    .on_hover_text(status);
                },
            );
            if self.undo_state.is_some()
                && chip(ui, "Undo", false, ACCENT)
                    .on_hover_text("Undo the last plate action · Cmd/Ctrl+Z")
                    .clicked()
            {
                self.undo_edit();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if chip(ui, "Echo", self.space, ACCENT)
                    .on_hover_text("A little stereo space around the notes")
                    .clicked()
                {
                    self.space = !self.space;
                }
                ui.spacing_mut().slider_width = 90.0;
                ui.add(egui::Slider::new(&mut self.gain, 0.0..=0.3).show_value(false))
                    .on_hover_text(format!("Output volume · {:.0}%", self.gain / 0.3 * 100.0));
                caption(ui, "OUTPUT");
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
        painter.circle_filled(center, side * 0.5, Color32::from_rgb(11, 20, 24));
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
            let responses = self.pulses[index].map(VisualResponse::new);
            let emphasis = ui.ctx().animate_bool_with_time(
                ui.scope_id().with(("trace", index)),
                self.hovered_layer.is_none_or(|i| i == index),
                0.18,
            );
            let c = layer.color.gamma_multiply(0.22 + 0.78 * emphasis);
            for response in responses.iter().filter(|p| p.energy > 0.005) {
                let origin = center + response.origin * side;
                if response.radius < 0.55 {
                    painter.circle_stroke(
                        origin,
                        response.radius * side,
                        Stroke::new(
                            0.8,
                            Color32::from_rgba_unmultiplied(
                                c.r(),
                                c.g(),
                                c.b(),
                                (response.energy * 110.0) as u8,
                            ),
                        ),
                    );
                }
                if response.broad {
                    painter.circle_filled(
                        center,
                        side * 0.47,
                        Color32::from_rgba_unmultiplied(
                            c.r(),
                            c.g(),
                            c.b(),
                            (response.energy * 9.0) as u8,
                        ),
                    );
                }
            }
            for (i, grain) in layer.pit.grains.iter().enumerate() {
                let p = layer.point(*grain, self.transport, index);
                let mut position = Vec2::new(p[0] as f32, p[1] as f32);
                let mut light = 0.0_f32;
                for response in &responses {
                    let (displacement, brightness) = response.at(position);
                    position += displacement;
                    light += brightness;
                }
                let point = center + position * side;
                light = light.min(1.0);
                if light > 0.02 {
                    painter.circle_filled(
                        point,
                        1.6 + light * 1.4,
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (light * 220.0) as u8),
                    );
                }
                if self.glow > 0.01 {
                    let strength = (self.glow * (0.055 + light as f64 * 0.12)) as f32;
                    let glow = Color32::from_rgba_premultiplied(
                        (c.r() as f32 * strength) as u8,
                        (c.g() as f32 * strength) as u8,
                        (c.b() as f32 * strength) as u8,
                        0,
                    );
                    painter.circle_filled(point, 3.0 + self.glow as f32 * 2.0 + light * 2.0, glow);
                }
                painter.circle_filled(
                    point,
                    0.55 + (i % 5) as f32 * 0.13 + light * 0.4,
                    Color32::from_rgba_unmultiplied(
                        c.r(),
                        c.g(),
                        c.b(),
                        (140.0 + (i % 110) as f32 + light * 70.0).min(255.0) as u8,
                    ),
                );
            }
        }
        for (index, layer) in self.layers.iter().enumerate().filter(|(_, l)| l.visible) {
            let angle = (music::scan_turn(self.transport, index) * std::f64::consts::TAU
                - std::f64::consts::FRAC_PI_2) as f32;
            let direction = Vec2::angled(angle);
            let emphasis = ui.ctx().animate_bool_with_time(
                ui.scope_id().with(("trace", index)),
                self.hovered_layer.is_none_or(|i| i == index),
                0.18,
            );
            let color = layer.color.gamma_multiply(0.22 + 0.78 * emphasis);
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
            "R E S O N A N C E   G A R D E N",
            egui::FontId::proportional(10.0),
            MUTED,
        );
        painter.text(
            outer.left_bottom() + Vec2::new(6.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            format!(
                "{} overlaid plates",
                self.layers.iter().filter(|l| l.visible).count()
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
        let color = self.layers[selected].color;
        let mut action = 0;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("PLATE {:02}", selected + 1))
                    .size(10.0)
                    .color(color),
            );
            if self.solo != Some(selected) && music::arrangement(self.transport, selected) < 0.01 {
                ui.label(RichText::new("Resting").size(10.0).color(MUTED))
                    .on_hover_text(
                        "This plate returns as the world unfolds. Solo auditions it now.",
                    );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("More", |ui| {
                    if ui.button("Resettle sand").clicked() {
                        action = 1;
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            self.layers.len() < MAX_LAYERS,
                            egui::Button::new("Duplicate plate"),
                        )
                        .clicked()
                    {
                        action = 2;
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(self.layers.len() > 1, egui::Button::new("Remove plate"))
                        .clicked()
                    {
                        action = 3;
                        ui.close();
                    }
                });
            });
        });
        let layer = &mut self.layers[selected];
        ui.add(
            egui::TextEdit::singleline(&mut layer.name)
                .font(egui::FontId::proportional(20.0))
                .frame(egui::Frame::NONE)
                .desired_width(270.0)
                .char_limit(48),
        );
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
        ui.horizontal(|ui| {
            for (tab, label) in [
                (EditorTab::Sound, "Sound"),
                (EditorTab::Appearance, "Appearance"),
            ] {
                let response = ui.add_sized(
                    Vec2::new(132.0, 28.0),
                    egui::Button::new(RichText::new(label).color(if self.editor_tab == tab {
                        PAPER
                    } else {
                        MUTED
                    }))
                    .fill(if self.editor_tab == tab {
                        LINE
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(Stroke::NONE)
                    .corner_radius(6.0),
                );
                if response.clicked() {
                    self.editor_tab = tab;
                }
            }
        });
        ui.add_space(2.0);
        match self.editor_tab {
            EditorTab::Sound => {
                for row in Instrument::ALL.chunks(2) {
                    ui.horizontal(|ui| {
                        for &instrument in row {
                            let hint = match instrument {
                                Instrument::Drone => "Slow & low",
                                Instrument::Pad => "Airy & sustained",
                                Instrument::Bell => "Bright & ringing",
                                Instrument::Pluck => "Short & delicate",
                            };
                            let active = layer.instrument == instrument;
                            if ui
                                .add_sized(
                                    Vec2::new(132.0, 44.0),
                                    egui::Button::new(
                                        RichText::new(format!("{}\n{}", instrument.label(), hint))
                                            .size(11.0)
                                            .color(if active { color } else { MUTED }),
                                    )
                                    .fill(if active {
                                        color.gamma_multiply(0.12)
                                    } else {
                                        INK
                                    })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if active {
                                            color.gamma_multiply(0.55)
                                        } else {
                                            LINE
                                        },
                                    ))
                                    .corner_radius(7.0),
                                )
                                .clicked()
                            {
                                layer.instrument = instrument;
                            }
                        }
                    });
                }
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    caption(ui, "STEREO");
                    ui.spacing_mut().slider_width = 155.0;
                    ui.add(egui::Slider::new(&mut layer.pan, -1.0..=1.0).show_value(false));
                    ui.label(
                        RichText::new(if layer.pan.abs() < 0.02 {
                            "C".into()
                        } else {
                            format!(
                                "{}{:.0}",
                                if layer.pan < 0.0 { "L" } else { "R" },
                                layer.pan.abs() * 100.0
                            )
                        })
                        .monospace()
                        .size(10.0)
                        .color(MUTED),
                    );
                });
            }
            EditorTab::Appearance => {
                ui.horizontal_top(|ui| {
                    dial(
                        ui,
                        "ROTATION",
                        &mut layer.rotation,
                        0.0..=360.0,
                        false,
                        "°",
                        color,
                    );
                    ui.vertical(|ui| {
                        caption(ui, "PIGMENT");
                        ui.add_space(8.0);
                        for (row_index, row) in COLORS.chunks(4).enumerate() {
                            ui.horizontal(|ui| {
                                for (column, &c) in row.iter().enumerate() {
                                    let name = [
                                        "Honey",
                                        "Sea glass",
                                        "Iris",
                                        "Rose",
                                        "Moss",
                                        "Sky",
                                        "Ember",
                                        "Pearl",
                                    ][row_index * 4 + column];
                                    let (rect, response) =
                                        ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                    ui.painter().circle_filled(rect.center(), 6.5, c);
                                    if c == layer.color {
                                        ui.painter().circle_stroke(
                                            rect.center(),
                                            9.5,
                                            Stroke::new(1.0, PAPER),
                                        );
                                    }
                                    if response.clicked() {
                                        layer.color = c;
                                    }
                                    response.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::Role::Button,
                                            true,
                                            format!("{name} pigment"),
                                        )
                                    });
                                    response
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(name);
                                }
                            });
                        }
                    });
                });
                ui.horizontal(|ui| {
                    caption(ui, "GLOW");
                    ui.spacing_mut().slider_width = 180.0;
                    ui.add(egui::Slider::new(&mut self.glow, 0.0..=1.0).show_value(false));
                    ui.label(
                        RichText::new(format!("{:.0}%", self.glow * 100.0))
                            .size(10.0)
                            .monospace()
                            .color(MUTED),
                    );
                });
            }
        }
        match action {
            1 => {
                self.remember_edit();
                let amount = self.layers[selected].pit.amount();
                self.layers[selected].pit.clear();
                self.layers[selected].pit.set_amount(amount);
            }
            2 => self.duplicate_plate(),
            3 => self.remove(selected),
            _ => {}
        }
    }

    fn remember_edit(&mut self) {
        self.undo_state = Some(UndoState {
            layers: self.layers.clone(),
            selected: self.selected,
            solo: self.solo,
            preset: self.preset,
        });
    }

    fn undo_edit(&mut self) {
        if let Some(previous) = self.undo_state.take() {
            self.layers = previous.layers;
            self.selected = previous.selected;
            self.solo = previous.solo;
            self.preset = previous.preset;
            self.hovered_layer = None;
        }
    }

    fn duplicate_plate(&mut self) {
        if self.layers.len() >= MAX_LAYERS {
            return;
        }
        self.remember_edit();
        let mut layer = self.layers[self.selected].clone();
        layer.name = format!("{} copy", layer.name.chars().take(40).collect::<String>());
        self.layers.push(layer);
        self.selected = self.layers.len() - 1;
    }

    fn add_plate(&mut self) {
        if self.layers.len() >= MAX_LAYERS {
            return;
        }
        self.remember_edit();
        let i = self.layers.len();
        self.layers.push(Layer::new(
            i,
            110.0 + i as f64 * 55.0,
            0.5,
            i as f64 * 20.0,
            COLORS[i],
        ));
        self.selected = i;
        self.editor_tab = EditorTab::Sound;
    }

    fn remove(&mut self, index: usize) {
        if self.layers.len() <= 1 {
            return;
        }
        self.remember_edit();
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
        self.hovered_layer = None;
    }

    fn layers(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            caption(ui, &format!("YOUR PLATES   {:02} / 06", self.layers.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (i, label) in [(2, "Ember"), (1, "Tidal"), (0, "Bloom")] {
                    if chip(ui, label, self.preset == i, MUTED)
                        .on_hover_text("Try this starting scene · Undo brings your plates back")
                        .clicked()
                    {
                        self.scene(i);
                    }
                }
                caption(ui, "STARTING SCENES");
            });
        });
        ui.add_space(4.0);
        let count = self.layers.len();
        let width =
            ((ui.available_width() - 82.0 - 8.0 * count as f32) / count as f32).clamp(144.0, 360.0);
        self.hovered_layer = None;
        let pointer = ui.input(|i| i.pointer.hover_pos());
        egui::ScrollArea::horizontal()
            .id_salt("plate-strip")
            .max_height(108.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, layer) in self.layers.iter_mut().enumerate() {
                        let selected = self.selected == i;
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(width, 102.0), Sense::click());
                        let hovered = pointer.is_some_and(|p| rect.contains(p));
                        if hovered {
                            self.hovered_layer = Some(i);
                        }
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                format!("Select {}", layer.name),
                            )
                        });
                        if response.clicked() {
                            self.selected = i;
                        }
                        let hover = ui.ctx().animate_bool(response.id.with("hover"), hovered);
                        let painter = ui.painter_at(rect);
                        painter.rect_filled(
                            rect,
                            10.0,
                            if selected {
                                Color32::from_rgb(23, 33, 37)
                            } else if hovered {
                                Color32::from_rgb(22, 30, 35)
                            } else {
                                PANEL
                            },
                        );
                        painter.rect_stroke(
                            rect,
                            10.0,
                            Stroke::new(
                                1.0,
                                if selected {
                                    layer.color.gamma_multiply(0.65)
                                } else {
                                    LINE
                                },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        if selected {
                            painter.line_segment(
                                [
                                    rect.left_top() + Vec2::new(18.0, 0.5),
                                    rect.right_top() + Vec2::new(-18.0, 0.5),
                                ],
                                Stroke::new(1.0, layer.color),
                            );
                        }
                        let compact = width < 235.0;
                        let preview_center = if compact {
                            rect.right_top() + Vec2::new(-25.0, 27.0)
                        } else {
                            rect.left_top() + Vec2::new(35.0, 38.0)
                        };
                        let radius = if compact { 17.0 } else { 24.0 };
                        painter.circle_filled(preview_center, radius + 2.0, INK);
                        painter.circle_stroke(preview_center, radius + 2.0, Stroke::new(0.6, LINE));
                        for grain in layer.pit.grains.iter().step_by(18) {
                            let point = layer.point(*grain, self.transport, i);
                            painter.circle_filled(
                                preview_center
                                    + Vec2::new(point[0] as f32, point[1] as f32) * radius * 1.9,
                                0.6,
                                layer.color.gamma_multiply(if layer.visible {
                                    0.8 + hover * 0.2
                                } else {
                                    0.25
                                }),
                            );
                        }
                        let activity = self.pulses[i]
                            .iter()
                            .map(|p| p.strength as f32)
                            .sum::<f32>()
                            .sqrt()
                            .min(1.0);
                        if !compact {
                            skin::meter(
                                &painter,
                                Rect::from_center_size(
                                    preview_center + Vec2::new(0.0, 39.0),
                                    Vec2::new(48.0, 3.0),
                                ),
                                activity,
                                layer.color,
                            );
                        }
                        let body = Rect::from_min_max(
                            rect.min + Vec2::new(if compact { 10.0 } else { 76.0 }, 10.0),
                            rect.max - Vec2::new(10.0, 8.0),
                        );
                        let mut card_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .id_salt(("plate-card", i))
                                .max_rect(body)
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );
                        {
                            let ui = &mut card_ui;
                            let text_width = if compact { width - 58.0 } else { width - 92.0 };
                            ui.set_max_width(text_width);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&layer.name).size(13.0).color(if selected {
                                        layer.color
                                    } else {
                                        PAPER
                                    }),
                                )
                                .truncate(),
                            );
                            let state = if layer.pit.muted || self.solo.is_some_and(|s| s != i) {
                                "Muted"
                            } else if layer.pit.grains.is_empty() {
                                "Empty"
                            } else if self.solo != Some(i)
                                && music::arrangement(self.transport, i) < 0.01
                            {
                                "Resting"
                            } else {
                                ""
                            };
                            let subtitle = if state.is_empty() {
                                layer.instrument.label().to_string()
                            } else {
                                format!("{} · {state}", layer.instrument.label())
                            };
                            ui.add(
                                egui::Label::new(RichText::new(subtitle).size(10.0).color(MUTED))
                                    .truncate(),
                            );
                            ui.set_max_width(body.width());
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().button_padding =
                                    Vec2::new(if compact { 6.0 } else { 8.0 }, 4.0);
                                if chip(ui, "Mute", layer.pit.muted, layer.color)
                                    .on_hover_text("Mute this voice · M")
                                    .clicked()
                                {
                                    layer.pit.muted = !layer.pit.muted;
                                }
                                if chip(ui, "Solo", self.solo == Some(i), layer.color)
                                    .on_hover_text("Hear this plate on its own · S")
                                    .clicked()
                                {
                                    self.solo = if self.solo == Some(i) { None } else { Some(i) };
                                }
                                if skin::eye(ui, layer.visible).clicked() {
                                    layer.visible = !layer.visible;
                                }
                            });
                        }
                        response.on_hover_text(
                            "Select to edit · Hover to trace this plate in the artwork",
                        );
                    }
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(74.0, 102.0), Sense::click());
                    ui.painter().rect_stroke(
                        rect,
                        10.0,
                        Stroke::new(1.0, LINE),
                        egui::StrokeKind::Inside,
                    );
                    let c = if count < MAX_LAYERS { MUTED } else { LINE };
                    let center = rect.center() - Vec2::new(0.0, 10.0);
                    for direction in [Vec2::X, Vec2::Y] {
                        ui.painter().line_segment(
                            [center - direction * 7.0, center + direction * 7.0],
                            Stroke::new(1.0, c),
                        );
                    }
                    ui.painter().text(
                        rect.center() + Vec2::new(0.0, 15.0),
                        egui::Align2::CENTER_CENTER,
                        if count < MAX_LAYERS {
                            "Add plate"
                        } else {
                            "Six plates"
                        },
                        egui::FontId::proportional(10.0),
                        c,
                    );
                    if response
                        .on_hover_text(if count < MAX_LAYERS {
                            "Add another voice and pattern"
                        } else {
                            "Your world has all six plates"
                        })
                        .clicked()
                        && count < MAX_LAYERS
                    {
                        self.add_plate();
                    }
                });
            });
    }

    fn shortcuts(&mut self, context: &egui::Context) {
        let typing = context.text_edit_focused();
        let (save, undo, focus, mute, solo, play, select) = context.input_mut(|i| {
            let save = i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)
                || i.consume_key(egui::Modifiers::CTRL, egui::Key::S);
            let undo = !typing
                && (i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)
                    || i.consume_key(egui::Modifiers::CTRL, egui::Key::Z));
            let focus = !typing && i.consume_key(egui::Modifiers::NONE, egui::Key::F);
            let mute = !typing && i.consume_key(egui::Modifiers::NONE, egui::Key::M);
            let solo = !typing && i.consume_key(egui::Modifiers::NONE, egui::Key::S);
            let play = !typing && i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
            let keys = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
            ];
            let select = if typing {
                None
            } else {
                keys.iter()
                    .position(|&key| i.consume_key(egui::Modifiers::NONE, key))
            };
            (save, undo, focus, mute, solo, play, select)
        });
        if save {
            self.save_world();
        }
        if undo {
            self.undo_edit();
        }
        if focus {
            self.immersive = !self.immersive;
            self.hovered_layer = None;
        }
        if mute {
            self.layers[self.selected].pit.muted = !self.layers[self.selected].pit.muted;
        }
        if solo {
            self.solo = if self.solo == Some(self.selected) {
                None
            } else {
                Some(self.selected)
            };
        }
        if play {
            self.toggle_play();
        }
        if let Some(index) = select.filter(|&i| i < self.layers.len()) {
            self.selected = index;
        }
        if context.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.immersive = false;
        }
    }

    fn view(&mut self, ui: &mut egui::Ui) -> Rect {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(INK).inner_margin(18.0))
            .show(ui, |ui| {
                self.header(ui);
                ui.add_space(10.0);
                self.music_controls(ui);
                ui.add_space(12.0);
                let height =
                    (ui.available_height() - if self.immersive { 60.0 } else { 210.0 }).max(240.0);
                ui.allocate_ui(Vec2::new(ui.available_width(), height), |ui| {
                    ui.horizontal_top(|ui| {
                        let width = (ui.available_width()
                            - if self.immersive { 0.0 } else { 320.0 })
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
                                .stroke(Stroke::new(1.0, LINE))
                                .corner_radius(12.0)
                                .inner_margin(14.0)
                                .show(ui, |ui| {
                                    ui.with_layout(
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_width(280.0);
                                            egui::ScrollArea::vertical()
                                                .id_salt("plate-editor")
                                                .max_height(height - 28.0)
                                                .auto_shrink([false, false])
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
                ui.add_space(8.0);
                ui.separator();
                self.status_bar(ui);
                ui.min_rect()
            })
            .inner
    }

    fn smoke(&mut self, context: &egui::Context) {
        if let Some(path) = &self.smoke_path {
            if self.smoke_start.elapsed() > Duration::from_secs(20) {
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if self.smoke_start.elapsed() > Duration::from_millis(1500) && !self.smoke_requested {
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
        self.shortcuts(&context);
        for layer in &mut self.layers {
            layer.pit.step(dt);
        }
        let program = self.program();
        if let Some(synth) = &mut self.smoke_synth {
            if synth.set_program(program).is_ok() {
                for _ in 0..(dt * 48000.0).round() as usize {
                    synth.next_frame(true, self.gain as f64, self.space);
                }
                self.transport = synth.transport();
                self.pulses = synth.pulses();
            }
        } else if self.audio.is_some() {
            if let Some((position, pulses)) = self.controls.feedback() {
                self.transport = position;
                self.pulses = pulses;
            }
        } else if self.preview_running {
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
        self.view(ui);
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

#[derive(Clone, Copy)]
struct VisualResponse {
    origin: Vec2,
    radius: f32,
    width: f32,
    energy: f32,
    broad: bool,
}

impl VisualResponse {
    fn new(pulse: Pulse) -> Self {
        let broad = matches!(pulse.instrument, Instrument::Drone | Instrument::Pad);
        let angle = pulse.turn * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
        Self {
            origin: if broad {
                Vec2::ZERO
            } else {
                Vec2::angled(angle as f32) * 0.28
            },
            radius: if broad {
                0.04 + pulse.age as f32 * 0.035
            } else {
                pulse.age as f32 * 0.15
            },
            width: if broad { 0.045 } else { 0.018 },
            energy: (pulse.strength as f32 * 4.0).min(1.0),
            broad,
        }
    }

    fn at(self, position: Vec2) -> (Vec2, f32) {
        if self.energy < 0.005 {
            return (Vec2::ZERO, 0.0);
        }
        let delta = position - self.origin;
        let distance = delta.length();
        let band = (1.0 - (distance - self.radius).abs() / self.width).max(0.0) * self.energy;
        (delta / distance.max(0.001) * band * 0.003, band)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plate_card_mute_buttons_are_independent_and_do_not_select_the_card() {
        let context = egui::Context::default();
        let mut app = Workspace::with_context(&context, None);
        let render = |app: &mut Workspace, events| {
            let mut output = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1040.0, 230.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    app.layers(ui);
                },
            );
            let centers = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == "Mute" => {
                        Some(text.pos + text.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            output.textures_delta.clear();
            centers
        };
        render(&mut app, vec![]);
        let centers = render(&mut app, vec![]);
        assert_eq!(centers.len(), 3);
        assert!(centers.windows(2).all(|p| p[1].x > p[0].x + 100.0));
        let pointer = centers[1];
        render(&mut app, vec![egui::Event::PointerMoved(pointer)]);
        for pressed in [true, false] {
            render(
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: pointer,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        assert!(!app.layers[0].pit.muted && app.layers[1].pit.muted && !app.layers[2].pit.muted);
        assert_eq!(app.selected, 0);
        assert_eq!(app.hovered_layer, Some(1));
    }

    #[test]
    fn workspace_fits_supported_sizes_with_six_plates_and_both_editor_tabs() {
        for size in [
            Vec2::new(1040.0, 760.0),
            Vec2::new(1320.0, 824.0),
            Vec2::new(1600.0, 1000.0),
        ] {
            for tab in [EditorTab::Sound, EditorTab::Appearance] {
                let context = egui::Context::default();
                let mut app = Workspace::with_context(&context, None);
                while app.layers.len() < MAX_LAYERS {
                    app.add_plate();
                }
                app.editor_tab = tab;
                let mut bounds = Rect::NOTHING;
                for _ in 0..2 {
                    let mut output = context.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| {
                            bounds = app.view(ui);
                        },
                    );
                    output.textures_delta.clear();
                }
                assert!(
                    bounds.right() <= size.x - 10.0,
                    "Horizontal overflow at {size:?}: {bounds:?}"
                );
                assert!(
                    bounds.bottom() <= size.y - 10.0,
                    "Vertical overflow at {size:?}: {bounds:?}"
                );
                app.immersive = true;
                let mut output = context.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ui| {
                        bounds = app.view(ui);
                    },
                );
                output.textures_delta.clear();
                assert!(
                    bounds.bottom() <= size.y - 10.0,
                    "Focus overflow at {size:?}: {bounds:?}"
                );
            }
        }
    }

    #[test]
    fn undo_restores_plate_edits_without_resetting_the_song() {
        let context = egui::Context::default();
        let mut app = Workspace::with_context(&context, None);
        app.transport = Transport {
            beat: 45.0,
            evolved: 22.0,
        };
        app.selected = 2;
        app.solo = Some(2);
        let grains = app.layers[2].pit.grains.clone();
        app.remove(1);
        app.undo_edit();
        assert_eq!(app.selected, 2);
        assert_eq!(app.solo, Some(2));
        assert_eq!(app.layers[2].pit.grains, grains);
        assert_eq!(app.transport.beat, 45.0);
        app.scene(2);
        app.undo_edit();
        assert_eq!(app.layers[2].pit.grains, grains);
        app.duplicate_plate();
        assert_eq!(app.layers.len(), 4);
        app.undo_edit();
        assert_eq!(app.layers.len(), 3);
    }

    #[test]
    fn keyboard_shortcuts_select_mute_and_focus_but_respect_text_entry() {
        let context = egui::Context::default();
        let mut app = Workspace::with_context(&context, None);
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        for (event, selected, muted, focus) in [
            (key(egui::Key::Num2), 1, false, false),
            (key(egui::Key::M), 1, true, false),
            (key(egui::Key::F), 1, true, true),
            (key(egui::Key::Escape), 1, true, false),
        ] {
            let mut output = context.run_ui(
                egui::RawInput {
                    events: vec![event],
                    ..Default::default()
                },
                |ui| {
                    app.shortcuts(ui.ctx());
                },
            );
            output.textures_delta.clear();
            assert_eq!(app.selected, selected);
            assert_eq!(app.layers[1].pit.muted, muted);
            assert_eq!(app.immersive, focus);
        }
        let mut name = String::from("Night garden");
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            ui.text_edit_singleline(&mut name).request_focus();
        });
        output.textures_delta.clear();
        let mut output = context.run_ui(
            egui::RawInput {
                events: vec![key(egui::Key::M), egui::Event::Text("m".into())],
                ..Default::default()
            },
            |ui| {
                app.shortcuts(ui.ctx());
                ui.text_edit_singleline(&mut name);
            },
        );
        output.textures_delta.clear();
        assert!(app.layers[1].pit.muted);
        assert!(name.contains('m'));
    }

    #[test]
    fn saved_world_restores_the_composition_and_bad_loads_preserve_it() {
        let context = egui::Context::default();
        let mut app = Workspace::with_context(&context, None);
        app.world_name = "Night garden".into();
        app.transport = Transport {
            beat: 67.0,
            evolved: 45.0,
        };
        app.selected = 2;
        app.solo = Some(1);
        app.layers[1].visible = false;
        app.layers[0].instrument = Instrument::Pluck;
        let original = app.saved_world();
        let mut bytes = Vec::new();
        original.write(&mut bytes).unwrap();
        app.scene(2);
        app.restore_world(World::read(bytes.as_slice()).unwrap())
            .unwrap();
        let mut restored = Vec::new();
        app.saved_world().write(&mut restored).unwrap();
        assert_eq!(bytes, restored);
        assert!(!app.playing && !app.preview_running && app.audio.is_none());
        let mut invalid = app.saved_world();
        invalid.selected = 99;
        assert!(app.restore_world(invalid).is_err());
        let mut unchanged = Vec::new();
        app.saved_world().write(&mut unchanged).unwrap();
        assert_eq!(bytes, unchanged);
    }

    #[test]
    fn visual_responses_need_real_note_energy_and_differ_by_instrument() {
        let silent = VisualResponse::new(Pulse::default());
        assert_eq!(silent.at(Vec2::new(0.04, 0.0)), (Vec2::ZERO, 0.0));
        let pulse = Pulse {
            frequency: 110.0,
            age: 0.4,
            duration: 5.0,
            turn: 0.2,
            strength: 0.2,
            instrument: Instrument::Drone,
        };
        let drone = VisualResponse::new(pulse);
        let bell = VisualResponse::new(Pulse {
            instrument: Instrument::Bell,
            ..pulse
        });
        assert!(drone.broad && !bell.broad);
        assert_ne!(drone.origin, bell.origin);
        let (movement, light) = drone.at(Vec2::new(drone.radius, 0.0));
        assert!(movement.length() > 0.0 && light > 0.0);
        let faded = VisualResponse::new(Pulse {
            strength: 0.0,
            ..pulse
        });
        assert_eq!(faded.at(Vec2::new(faded.radius, 0.0)), (Vec2::ZERO, 0.0));
    }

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
