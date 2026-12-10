# Live visual and generative instrument

Run `cargo run --offline --release --features live --bin cymatica-live`. The native app uses eframe/egui 0.38 and CPAL 0.18. These optional dependencies require Rust 1.95 or newer.

## Interaction

The instrument starts with three populated circular plates overlaid on one field. Bloom, Tidal, and Ember provide different frequency, rotation, amount, and pigment combinations. Selecting a scene replaces the current plates while preserving musical time and global musical settings. Up to six plates can be combined.

Each plate has Frequency, Sand, Rotation, and Stereo dials. Drag up/right to increase, use Shift for fine adjustments, scroll while hovering, or double-click to center the range. Frequency is logarithmic over 40–880 Hz; Sand controls 0–100%, Rotation 0–360 degrees, and Stereo ranges from left to right. Grain count is rounded amount times 5,000. Increasing amount seeds additional grains uniformly over the circular plate. Decreasing it preserves a prefix of the existing grains. Voice level is the square root of amount times internal gain; zero amount removes all grains and silences the layer.

Grains follow a bounded gradient toward nodes of a synthetic symmetric two-mode field. Frequency changes this field while retaining particles. A circular boundary constrains their movement. This is an artistic model, separate from the offline Kirchhoff–Love solver, rather than a simulation of measured plate acoustics or grain contact mechanics.

Pigment and Glow change the artwork. Hide/Show controls visual contribution independently of mute and solo. M mutes a voice; S solos it. Resettle sand redistributes one plate at its current amount. Immersive hides the plate editor and composition strip; Escape restores them. Global musical controls stay available in immersive view.

## Sand becomes music

Each plate's sand is summarized in 32 angular sectors, with fractional weighting between adjacent sectors. A sector holds normalized density and mean radial distance. The audio engine samples this profile at its current playhead position, counter-rotated by the plate's effective orientation. Turning Rotation therefore changes which sand region the playhead reads, and changes rhythmic accents, rests, and notes. Naturally symmetric patterns can produce equivalent phrases at symmetry angles.

The six playheads complete a revolution over 16, 24, 32, 20, 28, and 40 beats. Each sector boundary is a note opportunity. Sparse sectors rest; a recurring eight-step rhythm selects the remaining opportunities, with dense regions permitting additional accents. Density sets note strength, while radial distance offsets an eight-step melodic motif around the plate's frequency-derived register. The visual beam sweeps continuously, highlighting nearby grains; musical decisions occur on sector boundaries, rather than on individual grain collisions.

Floating uses a major pentatonic palette, Warm a major scale, and Dark a natural minor scale, all rooted in D. Frequency chooses the nearest scale register. Melodic offsets, harmony, and octave changes are quantized to that same palette, so plates share a musical vocabulary. Mood also sets note attack and decay: Floating is soft, Warm more articulated, and Dark slower and longer. Existing notes retain their attack when mood changes; the new mood affects subsequent notes.

Pace sets 30–120 beats per minute. Evolution advances a separate musical landscape clock. Every 32 evolved beats, the harmony follows a recurring degree progression, a deterministic variation can change one motif position, and some layers change octave. A slow envelope independently blooms and recedes each layer. Effective plate rotation drifts in alternating directions, changing phrasing and the artwork together. Variations depend on chapter and layer identity, giving the composition memory and recurring motifs without selecting unrelated random notes on every step.

At zero Evolution, the landscape clock holds its current value. Harmony, mutation, register, slow swells, and automatic rotation hold while playheads continue. Grains can still settle and edits still take effect. Evolution above zero resumes landscape changes without resetting the song.

## Timing and synthesis

The audio callback owns the transport and note scheduler. Beats accumulate from the sample clock and current pace; changing pace preserves the accumulated position. Program updates preserve transport and active notes. Each plate has four preallocated note slots with soft attacks, exponential decays, harmonic overtones, density-dependent level, and stereo placement. Each new note adds a small pan offset based on scan angle. Amount, mute, pan, timbre, output level, and echo transitions are smoothed over 40 ms. Stereo feedback echo and a final soft limiter bound output.

Listen opens the default device and begins at the silent visual preview's current musical position. Pause sound freezes musical time and note ages, smoothly mutes playback, and retains the position for resume. Oscillator phases and echo processing continue internally. Particle settling continues independently. Without an open audio device, a UI clock provides silent musical preview; after opening audio, the beams and automatic rotation follow a coherent snapshot of the audio transport.

A single UI writer publishes fixed-size voice parameters, angular profiles, rotations, and musical settings using atomic fields and a version counter. The callback makes one snapshot attempt per block and keeps the previous program if publication overlaps. It performs no allocation, file I/O, or locking. A separate versioned atomic publication carries beat and landscape time back to the UI. Initial transport is prepared before opening a stream, while there is no active audio writer.

## Export

Save artwork exports visible plate geometry at its current effective rotation, pigment, and glow to a standalone 1600 × 1600 SVG. The file embeds its dark background and blur filter. Export audio renders 5–120 seconds to stereo PCM16 48 kHz WAV on a background thread. Both use unique filenames in `output/`.

Audio export captures the current musical position, settings, and angular sand profiles. It runs the same generative scheduler forward, including future notes, motif variations, harmony, slow rotation, swells, and echo. It preserves amount, mute, solo, stereo, and output settings. It starts with fresh notes and delay state and ends with a fade; it is a new performance from the captured position, rather than an exact recording of live phases and echo tails. It does not simulate future grain settling or capture later edits. Compositions remain in memory; project persistence is not implemented.

## Verification

```sh
cargo test --offline --features live
cargo clippy --offline --all-targets --features live -- -D warnings
cargo run --offline --release --features live --bin cymatica-live -- --audio-check
cargo run --offline --release --features live --bin cymatica-live -- --smoke-test output/music-smoke.ppm
```

The graphical smoke test previews the normal composition, writes a PPM screenshot, and closes without opening audio. The silent audio check verifies default-device callbacks and stream errors. Automated checks cover rotation-dependent events and rendered audio, shared-scale membership, repeated motifs and later variation, zero-evolution behavior, distinct cycle lengths, sample-clock pace changes, preservation of time across program updates, pause and mute decay, nonconstant rendered energy, deterministic export, invalid profiles and transport, coherent program and transport publication, bounds, SVG visibility, and real dial input. The offline solver retains its separate checks.
