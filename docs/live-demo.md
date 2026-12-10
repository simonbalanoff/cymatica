# Live drawing instrument

Run `cargo run --offline --release --features live --bin cymatica-live`. The optional feature uses eframe/egui 0.38, wgpu through eframe, and CPAL 0.18. Those dependency versions raise the live application's compiler requirement to Rust 1.95; the reference core remains independent of them. The first fetch on a new machine needs network access. [eframe documentation](https://docs.rs/eframe/0.38.0/eframe/) and [CPAL documentation](https://docs.rs/cpal/0.18.2/cpal/) describe their platform requirements.

## Drawing to excitation

The canvas holds a 64 × 64 target density. A continuous segment-distance brush fills intermediate cells even when pointer events are far apart. Drawing sets coverage; erasing removes it. Empty targets silence the instrument rather than asking the inverse solver to normalize zero mass. Shape presets use this same brush. The drawing and simulation canvases preserve the plate's 5:4 aspect ratio.

The worker builds a catalog of the same 236 candidate responses as the default offline solver, retaining square roots of the equilibrium densities. It minimizes exactly the same squared Hellinger objective, including the complete density rather than only the requested pixels. Tests compare cached results against the offline solver. The selected response is recomputed with the reference forward model to obtain the actual diffusivity for grain stepping. The cache changes performance, not the inverse problem's definition.

Requests carry monotonically increasing drawing revisions and enter a bounded queue. Edits submit at most once every 75 ms; a full queue leaves the latest request pending in the UI. The worker discards superseded queued requests; the UI accepts only snapshots matching its current revision. While solving, the previous completed sound/visual response can remain as an audition, with the diagnostic label indicating an update. Export and clip capture require a match for the current revision.

The worker advances 8,000 independent grains at the reference model's validated step limit, with at most 16 steps per iteration. Unprocessed physical time is retained as displayed lag. Changing the requested field starts a new time interval and clears that interval's scheduling debt; grain positions carry across edits unless explicitly reseeded. This is a sequence of steady fields, not integration of a transient elastic plate. Snapshot queues are bounded; slow rendering cannot stall the audio callback.

## Audio and composition

Audio opens only after Listen or Play loop. It starts muted before the playing flag is set. The default device's sample rate and format are negotiated through CPAL; unsupported configurations produce a visible error. Missing audio hardware does not prevent drawing or offline WAV export. Stream errors mute playback and offer retry through Listen.

The callback owns a preallocated synthesizer. A single UI writer publishes an immutable, fixed-size program using atomic fields and a version counter; the callback takes at most one snapshot attempt per block and retains its prior program if publication overlaps. The callback performs no heap allocation, file access, or mutex locking. Audio stream errors only increment an atomic counter. This architecture avoids waiting on the UI and solver; it does not by itself prove deadline guarantees or measure underruns.

Up to eight captures retain drawings, matched frequencies, residuals, and thumbnails. Each loop clip has a fixed duration. The audio sample clock selects the clip, and the UI follows its published sample position. Adjacent tones overlap during the last 350 ms of each clip with cosine/sine equal-power envelopes. Oscillator phase persists across blocks, and a 20 ms gain smoother handles listening/volume changes. A one-clip loop is a sustained tone. Editing a target can change oscillator frequency without resetting its phase; this is an audition transition, not a modeled plate transient.

The optional Space effect is a preallocated stereo feedback delay with 271/389 ms delay lines and feedback 0.3. It is off by default and labeled artistic. Pure excitation and ambience use separate calculations. The volume control is dimensionless monitor gain, independent of the model's fixed 0.1 N source force.

WAV export runs on another thread and reuses the same program synthesizer at 48 kHz. It writes PCM16 stereo, an ending fade, one complete cycle for loop mode, and a manifest plus each target image. Its phase/delay state starts fresh, so it is a deterministic render of the sequence rather than a recording of the live output. It omits the unbounded delay tail. Exported metadata distinguishes artistic delay and nonphysical transitions. Project reloading, clip reordering, overlapping tracks, microphone input, and a spectrum view are not implemented.

## Verification

```sh
cargo test --offline --features live
cargo clippy --offline --all-targets --features live -- -D warnings
cargo run --offline --release --features live --bin cymatica-live -- --audio-check
cargo run --offline --release --features live --bin cymatica-live -- --smoke-test output/live-smoke.ppm
```

The silent audio check opens the default device with no audible signal, waits 250 ms, and requires callbacks with no reported stream errors. It does not test perceived sound quality or round-trip latency. The window smoke test draws a preset, waits for a matched simulation snapshot, requests a screenshot, saves a PPM, and closes the window. It needs a graphical session; it does not require an audio device. A missing screenshot indicates the smoke test did not finish its rendering path.

Automated tests cover real egui pointer input, rejection of stale revisions, brush continuity/erasure, equivalence to the offline inverse solver, atomic program publication, sample-clock sequencing, spectral content in successive clips, bounded transition steps, mute decay, stereo artistic processing, deterministic WAV export, and invalid programs. Physical calibration remains governed by the main model and validation documents.
