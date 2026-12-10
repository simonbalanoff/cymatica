# Roadmap

The current app has six layered plates, four voices, generative phrases and sections, note-driven visual effects, saved worlds, and SVG/WAV export. The desktop UI is tested at 1040 × 760 and larger. The reference physics engine remains available through the CLI.

Possible next steps:

- **Desktop distribution.** Package a macOS app and test native window and audio behavior on Linux and Windows.
- **Saved-world browser.** Add thumbnails and a choice of project folder. Keep older world versions readable when the format changes.
- **Transitions between worlds.** Move gradually between saved compositions while preserving musical time and allowing notes to decay.
- **Long playback sessions.** Measure callback timing, device recovery, and frame cost with all six plates active for extended runs.

The reference engine has a separate set of open questions: convergence across more grids and modal orders, tests against independent numerical solutions, and comparisons with measured plate and grain behavior. Those results would support changes to the physical model; they are not prerequisites for new musical voices or UI work.
