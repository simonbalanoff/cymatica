# Contributing

Bug reports, small fixes, and sound or UI improvements are welcome. For a larger change, open an issue first so its scope can be discussed.

## Build

Use Rust 1.95 or newer for the desktop app:

```sh
cargo run --locked --release --features live --bin cymatica-live
```

The `live` feature enables eframe/egui, wgpu, and CPAL. The default build contains the reference physics library and CLI without those dependencies. The core crate declares Rust 1.85 as its minimum; the desktop app has the higher requirement.

On Debian or Ubuntu, the desktop dependencies need these development packages:

```sh
sudo apt-get install libasound2-dev libudev-dev pkg-config libx11-dev libxi-dev libxrandr-dev libxcursor-dev libwayland-dev libxkbcommon-dev
```

The desktop app has been run on macOS. CI checks the core on macOS, Linux, and Windows and builds and tests the live feature on macOS. A successful build on another platform does not establish that its window and audio work correctly.

## Checks

Before submitting a change, run:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --features live -- -D warnings
cargo test --locked --features live
```

For changes limited to the reference engine, the same checks can run without `--features live`. Once dependencies are cached, `--offline` can be added to Cargo commands.

Test the behavior affected by the change. Audio work should cover timing, envelopes, finite output, and exports where relevant. UI work should be checked in the smallest supported window, 1040 × 760, as well as at a larger size. Keep the audio callback free of allocations, locks, and file access.

Saved worlds contain exact grain and musical state. Changes to their format need an explicit version change and tests for invalid files. Preserve the distinction between the app's artistic particle model and the separate reference physics model.

## Screenshots

On macOS, with a graphical session available:

```sh
bash scripts/capture_screenshots.sh
```

The script builds the app, captures the workspace, six-plate Appearance view, and Focus mode, then writes PNGs to `docs/screenshots/`. It uses macOS's `sips` utility to convert and size the captures. Raw PPM files stay in ignored `output/screenshots/`.

Screenshot mode runs the synthesizer silently during the Bloom section. Its ripples come from the same note feedback as normal playback. It opens no audio device and closes each window after capture.

## Native checks

A silent output-device check:

```sh
cargo run --locked --release --features live --bin cymatica-live -- --audio-check
```

A single window capture:

```sh
cargo run --locked --release --features live --bin cymatica-live -- --smoke-test output/check.ppm
```

The audio check verifies callbacks and stream errors. It does not measure perceived quality or latency. The window check needs a graphical session and does not run in normal CI.

## Pull requests

Describe the problem, the resulting behavior, and how you checked it. Include a screenshot for visible UI changes. Keep generated worlds, audio renders, and build output out of the PR.
