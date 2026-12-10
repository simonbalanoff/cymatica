# Cymatica

**Draw sound. Hear geometry.**

Cymatica explores composition through the inverse physics of vibrating plates. It includes a dependency-free Rust research engine and an optional native drawing and soundscape demo using egui/wgpu and CPAL. Particle physics runs on CPU; the window uses GPU rendering.

The foundation computes damped Kirchhoff–Love plate responses to point forces, searches for a single excitation frequency approximating an imported density, evolves independent stochastic grains, and exports the excitation as audio. Grain transport is an **uncalibrated diffusion approximation**, not a contact-mechanics sand simulation.

## Draw and listen live

```sh
cargo run --offline --release --features live --bin cymatica-live
```

Draw on the left and press **Listen**. The app searches the reference plate's physical responses while you edit and plays the best matching actuator tone. **Ring** and **Lattice** provide starting shapes. Use **Erase** or right-drag to remove marks; **Clear** silences an empty target. The right canvas switches between moving grains and predicted equilibrium, with separate residuals and a uniform baseline.

To compose, **Capture** a drawing, edit it, and capture another. **Play loop** sequences up to eight stored geometries; the duration slider sets each clip's length. **Pause sound** pauses the sample-clock sequence. **Stop loop** returns to the current drawing's tone. Click a clip thumbnail to edit it. **Space · artistic delay** adds optional stereo ambience, separately from the physical tone.

**Export WAV** saves the current audition or, while loop mode is selected, one complete sequence to a new `output/soundscape-…/` directory with target images and a JSON manifest. Drawings and the clip strip are otherwise kept in memory only. There is no project reload yet.

The live feature requires Rust **1.95+** and downloads its optional UI/audio dependencies on the first build. They are already cached in this development environment. On a fresh checkout, omit `--offline` for the first build. macOS 14.2+ is required by the selected CPAL backend. Linux additionally needs the platform's ALSA and window-system development libraries. Native runtime verification has been performed on this Mac; other desktop platforms have not been run locally.

The inverse model still searches one fixed-force tone at a time. Some drawings will sound identical because they share the same nearest achievable response. Loops use 350 ms equal-power tone crossfades; the canvas previews each steady response. Transient plate behavior during crossfades is not simulated. Stereo delay is an artistic effect, and arbitrary drawing reproduction is not guaranteed.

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

The next scientific milestone strengthens convergence and inverse evaluation. The first drawing workspace is implemented; broader inverse control, calibrated grains, and transient composition remain future work. Source code intentionally contains no comments; mathematical explanations and engineering decisions live in these documents.
