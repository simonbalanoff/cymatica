# Cymatica

A desktop instrument that turns moving sand patterns into ambient music.

Tune a plate, adjust its sand, and layer it with other plates. Rotating playheads read the patterns as notes. The music follows a shared scale, with repeating phrases that gradually change as you leave it playing.

![Cymatica with three layered plates and the Sound editor open](docs/screenshots/workspace.png)

## Run

Install Rust **1.95 or newer**, then run:

```sh
cargo run --locked --release --features live --bin cymatica-live
```

The first build downloads the UI and audio dependencies. The app is developed and tested on macOS; the selected audio backend requires macOS 14.2 or newer. Linux builds also need ALSA and window-system development packages. Windows and Linux desktop playback have not been tested locally.

## Play

- **Frequency** changes a plate's pattern and pitch range. **Sand** controls its grain count and volume.
- **Sound** offers four voices: drone, pad, bell, and pluck. **Appearance** holds rotation, pigment, and glow. Rotation changes the musical phrase as well as the image.
- **Mood** chooses a shared scale. **Pace** sets the speed. **Evolution** controls how quickly the harmony, arrangement, and plate rotation change; **Hold** pauses those changes.
- Up to six plates play together. Select a card to edit it, hover to identify its pattern, or use **Mute**, **Solo**, and the eye button to control its sound and visibility.
- **Worlds** saves compositions for later. **Export** saves the artwork as SVG or renders a WAV. Files go in `output/`.

The arrangement moves through Opening, Gathering, Bloom, Retreat, and Stillness. Some plates rest during quieter sections. Solo lets you hear a resting plate while you edit it.

The sand is an artistic simulation. Its movement shapes the notes and their visual responses; it is not a model of the sound radiated by a real plate.

## Screenshots

Appearance controls with all six plates in a smaller window:

![Six overlaid plates with the Appearance editor open](docs/screenshots/appearance.png)

Focus mode hides the plate editor and cards:

![Cymatica in Focus mode](docs/screenshots/focus.png)

## Shortcuts

| Key | Action |
| --- | --- |
| Space | Listen or pause |
| F / Escape | Enter or leave Focus mode |
| 1–6 | Select a plate |
| M / S | Mute or solo the selected plate |
| Cmd/Ctrl+S | Save a world |
| Cmd/Ctrl+Z | Undo the last plate action |

Drag or scroll a dial to adjust it. Hold Shift for fine control, right-click to type a value, or double-click to reset it. The **?** menu lists the shortcuts in the app.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --features live -- -D warnings
cargo test --locked --features live
```

The repo also includes a separate plate-physics library and CLI for numerical experiments. They run without the `live` feature.

- [User guide](docs/live-demo.md)
- [Contributing and build notes](CONTRIBUTING.md)
- [Architecture](docs/architecture.md)
- [Reference CLI](docs/reference.md)
- [Physics model and references](docs/model.md)
- [Roadmap](docs/roadmap.md)

## License

[MIT](LICENSE) © Simon Balanoff
