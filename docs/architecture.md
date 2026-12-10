# Architecture

Cymatica has two parts: the desktop instrument and a separate reference physics library and CLI. The app uses a synthetic circular sand model for making music. The reference engine uses a rectangular plate model for numerical experiments.

Both share one Rust crate. UI and device dependencies are optional behind the `live` feature. Neither the musical engine nor the reference physics code depends on a window or audio device.

## Desktop instrument

```mermaid
flowchart LR
    UI[Controls and grains] --> P[Voice parameters and angular profiles]
    P --> A[Audio callback]
    A --> D[Output device]
    A --> F[Musical time and active notes]
    F --> UI
    UI --> W[World files and exports]
```

The UI owns the plates and updates their grains on the CPU. It converts each pattern into 32 angular sectors containing density and mean radius. Frequency changes the field that moves the grains; rotation changes how the musical playhead reads the resulting pattern.

The audio callback owns musical time, note scheduling, oscillators, envelopes, and echo. A fixed-size program carries each plate's parameters, angular profile, voice type, and the shared musical settings. Atomic fields and a version counter let the callback read one complete program without waiting for the UI. An overlapping update leaves the previous program in use for that block.

The callback publishes musical time and active-note feedback through a separate versioned set of atomics. The UI uses that feedback for the playheads, ripples, and activity meters. Normal playback uses preallocated buffers and does not allocate, lock, or access files in the callback.

The UI caps a grain update at 50 ms to avoid large visual jumps. Music follows the audio sample clock, so a slow frame does not change the song's pace. Before audio starts, the UI provides a silent playhead preview.

### Musical structure

The playheads loop over 16, 24, 32, 20, 28, and 40 beats. Sector density controls accents and rests; radius contributes to the melodic phrase. Notes are quantized to the shared mood's scale.

Evolution advances a second clock. It controls harmony and motif changes, slow rotation, layer swells, and the arrangement. The arrangement has a 144-beat cycle measured on that clock, with six-beat transitions between sections. Holding evolution stops this clock while ordinary musical time continues.

Each voice has eight note slots. Drone, pad, bell, and pluck differ in register, partials, envelopes, and minimum note spacing. Active notes keep their original voice when a selector changes. Solo bypasses a plate's arrangement rest so it can be auditioned.

### Files

World files use a versioned binary format with bounded strings and counts. A load validates the complete file before changing the app. The snapshot includes grain positions and random state, plate settings, and musical time. Notes and delay buffers are rebuilt when playback resumes.

Audio export runs on a background thread with the same synthesizer. It starts at the saved musical position using a fixed copy of the angular profiles. The generator continues its musical changes, but no future grain motion or UI edits enter the render. SVG export writes the visible grain positions and glow.

## Code map

| File or module | Responsibility |
| --- | --- |
| `src/bin/live.rs` | Native entry point, window options, diagnostic modes |
| `src/bin/live/workspace.rs` | App state, controls, drawing, world browser, exports |
| `src/bin/live/skin.rs` | Theme and custom widgets |
| `src/bin/live/audio_device.rs` | CPAL stream and atomic program/feedback transfer |
| `src/bin/live/workspace_tests.rs` | UI layout and interaction tests |
| `src/music.rs` | Scales, motifs, playheads, voices, and arrangement |
| `src/sand.rs` | Circular particles, note synthesis, and WAV rendering |
| `src/world.rs` | World validation and serialization |

Window rendering uses wgpu through eframe. Particle stepping and synthesis run on the CPU.

## Reference engine

| Module | Responsibility |
| --- | --- |
| `plate` | Plate parameters, analytical modes, point sources, complex response |
| `grid` | Sampled fields, modal cache, diffusion, equilibrium density |
| `inverse` | Frequency candidates, density loss, ranked results |
| `particles` | Seeded stochastic trajectories and density histograms |
| `audio` | Excitation oscillator and mono WAV writer |
| `output` | PGM images and SVG comparison |
| `main` | CLI commands and experiment metadata |

`instrument` and `soundscape` retain the earlier density-drawing, cached-search, and tone-sequence experiments. They have library tests but are not used by the current desktop workspace.

The reference engine stores the modal basis in mode-major `f64` arrays. A 64 × 64 grid with 64 modes uses 2 MiB for that cache; the library limits cache allocations to 128 MiB. Frequency search is a finite enumeration, so its result is the minimum over the candidates it actually evaluates.

See [the model](model.md) for equations and [validation](validation.md) for what the tests cover.
