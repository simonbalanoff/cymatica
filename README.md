# Cymatica

**Worlds from sand.**

Cymatica is a visual sound instrument. Tune circular sand plates, overlay their luminous patterns, and build a layered ambient world. The native app uses egui/wgpu and CPAL; the repository also includes an independent, dependency-free Rust plate-physics research engine.

## Shape a world

```sh
cargo run --offline --release --features live --bin cymatica-live
```

The app opens with three populated plates in a gold, teal, and violet composition. Select a plate and drag its **Frequency** dial to reshape the pattern. Its **Sand** dial controls grain count and voice level across the entire 0–100% range; zero removes all grains and silences that voice. There is no pouring interaction.

Each plate has a sweeping playhead. Dense sand regions create accents, radial distribution shapes the notes, and different cycle lengths weave the plates into interlocking phrases. **Rotation** shifts the pattern against its playhead, changing the timing and melody. Frequency establishes the plate's pattern and pitch register, rather than sustaining one tone.

Choose **Floating**, **Warm**, or **Dark** to give every plate a shared musical palette. **Pace** controls the speed. **Evolution** slowly changes harmony, motif variations, registers, layer swells, and plate rotation. Set Evolution to zero to hold the current musical landscape while the playheads keep moving. Recurring eight-step motifs provide continuity as the composition evolves.

Choose a **Pigment**, adjust **Glow**, and use **Stereo** to place each voice. Drag dials up/right to increase, hold Shift for fine control, scroll over a dial, or double-click to center it. Press **Listen** to hear the composition. **Pause sound** or the spacebar pauses musical time and mutes playback; the sand continues settling. Before opening audio, the playheads preview silently. Playback begins at that preview position.

Up to six plates overlay on one circular field and play simultaneously. Select a plate card to edit it. **M** mutes its audio, **S** solos its audio, and **Hide / Show** controls its visual contribution independently. **+ Add plate** adds a populated layer. **Bloom**, **Tidal**, and **Ember** replace the composition with different starting scenes. **Resettle sand** redistributes the selected plate without changing its amount.

**Immersive** hides the editing panels to focus on the composition; Escape brings them back. **Save artwork** exports the visible plates as a standalone SVG. **Export audio** in the control panel renders 5–120 seconds of the current audible mix to stereo WAV. Both save unique files in `output/`.

Audio export starts at the current musical position and continues the generative song, including future notes, harmony changes, slow rotation, swells, and echo. It captures the current sand patterns and settings; it does not record future edits or simulate future grain movement. Oscillator phases and echo start fresh, so export is a new performance from that position rather than a recording of the live output. Compositions remain in memory for this session; project save/reload is not implemented. Particle motion and synthesis are artistic models, rather than calibrated sand mechanics or plate acoustics.

The live feature requires Rust **1.95+**. Its optional UI/audio dependencies are cached in this development environment. On a fresh checkout, omit `--offline` for the first build. macOS 14.2+ is required by the selected CPAL backend. Linux additionally needs ALSA and window-system development libraries.

## Run an offline experiment

Requires Rust with Cargo and edition 2024 support. Rust 1.99.1 on macOS ARM64 was verified; the declared core minimum of 1.85 has not yet been tested. The offline engine compiles without third-party crates. A fresh checkout may need an initial `cargo fetch --locked` to resolve the optional dependencies before using Cargo's offline mode.

```sh
cargo test --offline
cargo run --offline --release -- demo output/demo
open output/demo/comparison.svg
afplay output/demo/excitation.wav
```

The final two commands are macOS conveniences. Playback is explicit. The WAV contains a normalized actuator tone with a short fade; it does not predict the sound radiated by a plate or specify a calibrated shaker voltage.

The demo creates a synthetic target with the same forward model used by the inverse solver. Its near-zero equilibrium loss is a consistency check, **not experimental validation**. The particle panel shows the finite-time simulation independently and generally has a different loss. All panels use normalized coordinates.

```sh
cargo run --offline --release -- modes 8
cargo run --offline --release -- forward 487.35 output/tone
cargo run --offline --release -- solve output/demo/target.pgm output/recovered
cargo bench --offline --bench reference
python3 scripts/validate_artifacts.py output/demo
```

Choose a new output directory for each run. Targets must be ASCII P2 PGM images, 32–1024 cells per axis, within the modal cache memory limit. Bright pixels indicate desired particle density; black pixels request no particles. An all-black image is rejected. The CLI fixes the plate, actuator, diffusion, modal order, and search bounds for reproducibility; the library exposes configurable values. Images map to the entire plate without cropping, translation, rotation, or automatic aspect correction.

Each experiment exports:

| File | Meaning |
| --- | --- |
| `comparison.svg` | Target, predicted equilibrium, finite-time particle positions |
| `run.json` | Physical parameters, seed, time step, separate losses, assumptions |
| `target.pgm`, `equilibrium.pgm`, `particles.pgm` | Peak-scaled 16-bit density images; quantized, not raw SI fields |
| `excitation.wav` | Three seconds of mono 48 kHz PCM16 excitation monitoring |
| `candidates.csv` | Ranked frequencies and residuals, for inverse runs |

The score is squared Hellinger distance between normalized densities, from 0 (equal) to 1 (disjoint). A low score describes this model and search domain only. Compare it with the uniform-density baseline in `run.json`; no physical-achievability probability is reported.

## Foundations and next steps

- [Research and feasibility](docs/research.md)
- [Mathematical model, units, and limitations](docs/model.md)
- [Architecture and technology decisions](docs/architecture.md)
- [Incremental roadmap and acceptance gates](docs/roadmap.md)
- [Validation and benchmark procedure](docs/validation.md)

The live sand instrument is independent of the offline inverse solver. Future work includes saving worlds, richer sound design, and calibrated grains. Source code intentionally contains no comments; mathematical explanations and engineering decisions live in these documents.
