# Live visual and generative instrument

Run `cargo run --offline --release --features live --bin cymatica-live`. The native app uses eframe/egui 0.38 and CPAL 0.18. These optional dependencies require Rust 1.95 or newer.

## Interaction

The instrument starts with three populated circular plates overlaid on one field. Bloom, Tidal, and Ember provide different frequency, rotation, amount, and pigment combinations. Selecting a scene replaces the current plates while preserving musical time and global musical settings. Up to six plates can be combined.

Each plate has Frequency, Sand, Rotation, and Stereo dials. Drag up/right to increase, use Shift for fine adjustments, scroll while hovering, use the arrow keys after focusing a dial, right-click to enter a precise value, or double-click to reset it. Frequency is logarithmic over 40–880 Hz; Sand controls 0–100%, Rotation 0–360 degrees, and Stereo ranges from left to right. Grain count is rounded amount times 5,000. Increasing amount seeds additional grains uniformly over the circular plate. Decreasing it preserves a prefix of the existing grains. Voice level is the square root of amount times internal gain; zero amount removes all grains and silences the layer.

Grains follow a bounded gradient toward nodes of a synthetic symmetric two-mode field. Frequency changes this field while retaining particles. A circular boundary constrains their movement. This is an artistic model, separate from the offline Kirchhoff–Love solver, rather than a simulation of measured plate acoustics or grain contact mechanics.

Pigment and Glow change the artwork. Hide/Show controls visual contribution independently of mute and solo. M mutes a voice; S solos it. Resettle sand redistributes one plate at its current amount. Focus hides the plate editor and composition strip; F toggles it and Escape restores the editor. Global musical controls stay available in Focus view.

## Workspace layout and interaction

The workspace uses one skin for surfaces, typography, rotary dials, selectable chips, activity meters, the logo, and eye controls. Mood, pace, evolution, and the five-stage journey rail share a compact top strip. Hold toggles evolution between zero and its previous nonzero setting. Playback, Worlds, Export, Focus, and the shortcut guide live in the main toolbar; output level and Echo live in the footer. Notices truncate in the footer with their full text available on hover, so long filenames and errors do not push the layout out of the window.

The plate editor keeps frequency and sand dials visible and separates Sound from Appearance. Sound contains four voice buttons and stereo placement; Appearance contains a smaller rotation dial, eight named pigment swatches, and glow. The More menu groups resettling, duplication, and removal. At the minimum 1040 × 760 window size, six compact plate cards and the principal controls fit within the workspace. The editor retains scrolling for enlarged fonts or exceptional content; the plate strip also supports horizontal scrolling.

Each plate card includes a miniature of its current pattern, explicit Mute and Solo controls, and an eye toggle. Wider cards show an envelope activity meter. Hovering a visible card smoothly dims the other visual layers, helping identify its contribution without changing sound. Cards and their child buttons have separate interaction regions: muting a voice does not select its card. Selected cards have a border, top accent, and highlighted title.

The one-level Undo state covers scene replacement, adding, duplicating, removing, and resettling plates. It restores exact plate state, selection, solo, and the starting-scene indicator without rewinding musical time or restarting audio. Loading a saved world clears this local undo state. Continuous dial changes use their own reset controls rather than entering this history.

Shortcuts are Space (playback), F/Escape (Focus), 1–6 (plate selection), M/S (selected mute/solo), Cmd/Ctrl+S (save snapshot), and Cmd/Ctrl+Z (undo plate action). Text fields retain normal text entry and native text undo; global save remains available. Dials support drag, scroll, fine Shift-drag, arrow keys, reset, and a context menu for exact values. The shortcut guide is available from ? in the toolbar.

## Sand becomes music

Each plate's sand is summarized in 32 angular sectors, with fractional weighting between adjacent sectors. A sector holds normalized density and mean radial distance. The audio engine samples this profile at its current playhead position, counter-rotated by the plate's effective orientation. Turning Rotation therefore changes which sand region the playhead reads, and changes rhythmic accents, rests, and notes. Naturally symmetric patterns can produce equivalent phrases at symmetry angles.

The six playheads complete a revolution over 16, 24, 32, 20, 28, and 40 beats. Each sector boundary is a note opportunity. Sparse sectors rest; a recurring eight-step rhythm selects the remaining opportunities, with dense regions permitting additional accents. Density sets note strength, while radial distance offsets an eight-step melodic motif around the plate's frequency-derived register. The visual beam sweeps continuously; musical decisions occur on sector boundaries, rather than on individual grain collisions.

Floating uses a major pentatonic palette, Warm a major scale, and Dark a natural minor scale, all rooted in D. Frequency chooses the nearest scale register. Melodic offsets, harmony, and octave changes are quantized to that same palette, so plates share a musical vocabulary. Mood influences note decay, while Dark also lengthens attacks. The selected instrument supplies its attack shape and register. Existing notes retain their instrument and envelope when controls change; new choices affect subsequent notes.

Pace sets 30–120 beats per minute. Evolution advances a separate musical landscape clock. Every 32 evolved beats, the harmony follows a recurring degree progression, a deterministic variation can change one motif position, and some layers change octave. A slow envelope independently blooms and recedes each layer. Effective plate rotation drifts in alternating directions, changing phrasing and the artwork together. Variations depend on chapter and layer identity, giving the composition memory and recurring motifs without selecting unrelated random notes on every step.

At zero Evolution, the landscape clock holds its current value. Harmony, mutation, register, slow swells, and automatic rotation hold while playheads continue. Grains can still settle and edits still take effect. Evolution above zero resumes landscape changes without resetting the song.

## Voices, sections, and visual responses

Deep drone plays an octave lower with a slow attack and long decay. Soft pad blends a slightly detuned fundamental and harmonics with a swelling attack. Glass bell plays an octave higher with inharmonic overtones that decay quickly. Pluck uses a fast attack and decaying upper harmonics. The scheduler waits at least 4, 2, 1, and 0.5 beats between notes for these voices, respectively, accepting the next eligible sand event after that interval rather than forcing every voice onto fixed angular sectors. Existing notes finish with their original voice when the selector changes. Partial frequencies above the synthesis sample rate's guard band are omitted.

Every 144 evolved beats, the arrangement passes through Opening (0–24), Gathering (24–56), Bloom (56–96), Retreat (96–120), and Stillness (120–144). Each section assigns layer levels, including complete rests, and six evolved beats ease between adjacent sections. Bass and pad layers form the opening; additional plates arrive in Gathering and Bloom and fall away again. The title bar displays the current section. Resting plates are labeled in their cards and editor. Solo bypasses the selected plate's arrangement rest so it can always be auditioned. Zero Evolution freezes the section and its transition, as well as the other landscape changes.

Visual responses come from the synthesizer's active notes. Drone and pad notes create broad, expanding rings and a subtle wash of light; bells and plucks create smaller localized waves centered along the note's original scan direction. Grains in the wave band brighten and receive a small display displacement, leaving their simulation positions intact. Response energy follows the sounding envelope and layer/output gain, so mute, amount changes, section fades, and pause affect both sound and response. Hidden plates are omitted from the visual field. Before audio starts, playheads preview silently but no note responses are fabricated. Echo tails are not separately visualized.

## Saved worlds

Worlds contains an editable world name, Save a new snapshot, and a list of previously saved snapshots with the newest first. Files are written to unique paths in `output/worlds/`. They survive app restarts when launched from the same working directory. Each snapshot contains exact grain coordinates, grain generator state and motion, per-plate frequency, internal gain, instrument, name, rotation, stereo position, pigment, visibility, mute, selection, solo, musical settings, transport, master level, glow, and echo setting.

The `.cym` format starts with a versioned signature and uses bounded strings, explicit layer/grain counts, and little-endian numeric fields. Loading checks the signature, bounds, enum values, UTF-8, finite numeric ranges, circular grain bounds, and the absence of trailing data before changing the app. Invalid files leave the current composition intact. A successful load closes the current audio stream, clears note feedback, and restores the saved position paused. Listen opens a fresh stream at that position. Note envelopes and echo state begin fresh; a world is a compositional snapshot, rather than a recording of audio buffers. Every save is a new file, leaving previous snapshots available.

## Timing and synthesis

The audio callback owns the transport and note scheduler. Beats accumulate from the sample clock and current pace; changing pace preserves the accumulated position. Program updates preserve transport and active notes. Each plate has eight preallocated note slots with soft attacks, exponential decays, harmonic overtones, density-dependent level, and stereo placement. Each new note adds a small pan offset based on scan angle. Amount, mute, pan, timbre, output level, and echo transitions are smoothed over 40 ms. Stereo feedback echo and a final soft limiter bound output.

Listen opens the default device and begins at the silent visual preview's current musical position. Pause sound freezes musical time and note ages, smoothly mutes playback, and retains the position for resume. Oscillator phases and echo processing continue internally. Particle settling continues independently. Without an open audio device, a UI clock provides silent musical preview; after opening audio, the beams and automatic rotation follow a coherent snapshot of the audio transport.

A single UI writer publishes fixed-size voice parameters, angular profiles, rotations, and musical settings using atomic fields and a version counter. The callback makes one snapshot attempt per block and keeps the previous program if publication overlaps. It performs no allocation, file I/O, or locking. A separate versioned atomic publication carries beat, landscape time, and up to eight active-note pulses per layer back to the UI. Pulses include frequency, age, duration, scan angle, instrument, and envelope strength scaled by current layer and output gain. Initial transport is prepared before opening a stream, while there is no active audio writer.

## Export

Export → Save artwork exports visible plate geometry at its current effective rotation, pigment, and glow to a standalone 1600 × 1600 SVG. The file embeds its dark background and blur filter. Export → Render soundscape renders 5–120 seconds to stereo PCM16 48 kHz WAV on a background thread. Both use unique filenames in `output/`.

Audio export captures the current musical position, settings, and angular sand profiles. It runs the same generative scheduler forward, including future notes, motif variations, harmony, slow rotation, swells, and echo. It preserves amount, mute, solo, stereo, and output settings. It starts with fresh notes and delay state and ends with a fade; it is a new performance from the captured position, rather than an exact recording of live phases and echo tails. It does not simulate future grain settling or capture later edits. World persistence is available separately through the Worlds menu.

## Verification

```sh
cargo test --offline --features live
cargo clippy --offline --all-targets --features live -- -D warnings
cargo run --offline --release --features live --bin cymatica-live -- --audio-check
cargo run --offline --release --features live --bin cymatica-live -- --smoke-test output/music-smoke.ppm
```

The graphical smoke test runs the real synthesizer silently during Bloom, uses its active-note feedback to render visual responses, writes a PPM screenshot, and closes without opening an audio device. The silent audio check verifies default-device callbacks and stream errors. Automated checks cover rotation-dependent events and rendered audio, shared-scale membership, repeated motifs and later variation, zero-evolution behavior, distinct cycle lengths, sample-clock pace changes, preservation of time across program updates, pause and mute decay, nonconstant rendered energy, deterministic export, invalid profiles and transport, coherent program and transport publication, bounds, SVG visibility, and real dial input. Additional checks cover distinct instrument registers, attacks, decay and inharmonic spectra; real section rests and smooth transitions; solo during rests; envelope feedback and mute/pause decay; visual wave displacement; exact world round trips including future grain randomness; corrupted files; and atomic restoration without mutating the current world on failure. UI checks also exercise real card-button pointer input, text-entry-safe shortcuts, undo without resetting musical time, and bounds at 1040 × 760, 1320 × 824, and 1600 × 1000 with six plates, both editor tabs, and Focus view. Native screenshots were reviewed for the standard workspace, the smallest six-plate Appearance layout, and Focus mode. The offline solver retains its separate checks.

Additional native layout checks:

```sh
cargo run --offline --release --features live --bin cymatica-live -- --smoke-test output/ui-compact.ppm --smoke-size=1040x760 --smoke-six --smoke-look
cargo run --offline --release --features live --bin cymatica-live -- --smoke-test output/ui-focus.ppm --smoke-focus
```
