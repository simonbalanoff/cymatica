# Validation

## Automated checks

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --features live -- -D warnings
cargo test --locked --features live
```

Without `--features live`, the tests run without native UI or audio dependencies. CI runs those checks on macOS, Linux, and Windows. The live feature is built and tested on macOS.

The tests cover:

- Musical scales, repeating motifs, later variations, and rotation-dependent notes.
- Sample-clock timing through pace changes, pause, and program updates.
- Voice registers, attacks, decays, inharmonic partials, mute behavior, and finite output.
- Arrangement rests, smooth section transitions, and solo during a rest.
- Note feedback, visual wave displacement, exact world round trips, and rejected corrupt files.
- Pointer and keyboard input, independent card buttons, undo, and layout bounds with six plates.
- Reference modal frequencies, scaling, force balance, boundaries, inverse search, diffusion, and exported artifacts.

These checks establish numerical and software behavior. They do not establish physical calibration, perceptual sound quality, audio latency, or callback deadline guarantees.

## Native checks

The output-device check is silent and requires audio hardware:

```sh
cargo run --locked --release --features live --bin cymatica-live -- --audio-check
```

It opens the default device and requires callbacks with no reported stream errors.

For the window and visual responses, see the [screenshot instructions](../CONTRIBUTING.md#screenshots). Screenshot mode runs the synthesizer silently during Bloom, captures the window, and closes. It needs a graphical session but no audio device.

Review the ordinary workspace, the six-plate Appearance view at the minimum size, and Focus mode after layout changes. Check the controls as well as the image: clipped text, hidden actions, card selection, and mute/solo behavior are easy to miss in a static capture.

## Reference artifacts

Use a new output directory for each run:

```sh
cargo run --locked --release -- demo output/validation
python3 scripts/validate_artifacts.py output/validation
```

The Python script reads the generated metadata, SVG, PGM images, candidate ranking, and WAV. It checks dimensions, ranges, recorded duration, PCM format, fades, and the excitation frequency.

The synthetic inverse test uses a target made by the same forward model. A close match checks internal consistency. Finite-time particle density is evaluated separately from the predicted equilibrium because sampling noise and incomplete settling affect it.

## Benchmarks

```sh
cargo bench --locked --bench reference
```

The harness reports field evaluation, inverse search, one particle step, and oscillator block generation as JSON Lines. Each workload has one warmup and 11 timed samples. It reports the median and nearest-rank p95; no wall-clock thresholds are enforced in CI.

For published measurements, record the commit and whether the tree is modified, Rust version, operating system, hardware, power mode, and competing workload. The benchmark measures core computation, not end-to-end audio latency. Fixed seeds give repeatability within a build and platform, not guaranteed bit-for-bit agreement across different math libraries.
