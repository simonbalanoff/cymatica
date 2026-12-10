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
