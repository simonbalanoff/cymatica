# Using Cymatica

Run the desktop app:

```sh
cargo run --locked --release --features live --bin cymatica-live
```

The window starts with three plates. Press **Listen** or Space to hear them. The playheads move silently before playback starts, so you can also work on the image without opening an audio device.

## Plates

Select a plate card to edit it. Hovering a card dims the other patterns so you can see which grains belong to it.

**Frequency** changes the pattern and its pitch range, from 40 to 880 Hz. **Sand** controls how many grains are on the plate and how loud its voice is. Zero sand silences that plate.

Drag a dial up or right to increase it. Shift makes the adjustment finer. You can also scroll, use arrow keys after focusing the dial, or right-click to enter a number. Double-click resets it.

### Sound

Each plate can use one of four voices:

| Voice | Character |
| --- | --- |
| Deep drone | Low notes, slow attacks, long decays |
| Soft pad | Slightly detuned tones that swell into each other |
| Glass bell | Higher notes with ringing, inharmonic overtones |
| Pluck | Short notes with a sharp attack |

The Stereo control places the voice between the left and right channels. Voice changes apply to new notes; notes already playing finish with their original sound.

### Appearance

Rotation turns the pattern against its playhead, changing which parts of the sand it reads and when. Pigment changes the plate's color. Glow adjusts the light around its grains.

Notes also affect the image. Drones and pads produce broad ripples; bells and plucks produce smaller waves and sparks. Their brightness follows the sounding notes, including volume changes and mute. The echo tail is not drawn separately.

### Managing plates

Use **Add plate** for another layer, up to six. Each card has Mute, Solo, and an eye button. The eye controls visibility independently of sound.

The editor's **More** menu contains Resettle sand, Duplicate plate, and Remove plate. Bloom, Tidal, and Ember are starting scenes that replace the current plates. **Undo** restores the previous plates after one of these actions without restarting the song. Dial adjustments are not part of that undo history.

## How the music changes

Mood gives the plates a shared scale: Floating uses a major pentatonic scale, Warm uses a major scale, and Dark uses a natural minor scale. All three are rooted in D.

Pace sets the speed from 30 to 120 bpm. Different playhead lengths let the plates repeat at different rates.

Evolution changes the harmony, melodic variations, register, automatic rotation, and arrangement over time. The arrangement passes through Opening, Gathering, Bloom, Retreat, and Stillness. A plate marked Resting is waiting for a later section. Solo lets you audition it during that rest.

**Hold** freezes those changes and resumes at the previous Evolution setting when released. The playheads keep moving while held, and manual edits still take effect.

Pause stops musical time and fades the output. The grains continue settling. Listen resumes from the same musical position.

## Saved worlds

Open **Worlds**, enter a name, and choose **Save a new snapshot**. Each save creates a separate `.cym` file in `output/worlds/`. Saved worlds appear in that menu, newest first, after restarting from the same working directory.

A world saves the grains, voices, colors, controls, mute and solo settings, and musical position. Loading restores it paused. Press Listen to continue. The note envelopes and echo start fresh; saved worlds do not contain audio buffers.

## Export

The **Export** menu has two options:

- **Save artwork · SVG** saves the visible plates, their current rotations, and glow.
- **Render soundscape · WAV** renders 5–120 seconds of stereo audio from the current musical position.

Both write new files under `output/`. The WAV continues generating notes and arrangement changes using the current sand patterns. It does not capture later edits or continue the grain simulation.

**Focus** hides the editor and plate cards. The musical controls remain available. Press F to toggle it or Escape to return to the editor.

## Shortcuts

| Key | Action |
| --- | --- |
| Space | Listen or pause |
| F / Escape | Enter or leave Focus |
| 1–6 | Select a plate |
| M / S | Mute or solo the selected plate |
| Cmd/Ctrl+S | Save a world |
| Cmd/Ctrl+Z | Undo the last plate action |

The **?** menu includes the shortcuts and dial controls. Typing in a name field keeps normal text-entry behavior.
