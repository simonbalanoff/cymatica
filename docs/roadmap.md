# Incremental development roadmap

Progress is gated by independently reproducible evidence, not by visually convincing output. No calendar estimates are assigned before profiling the next stage.

| Milestone | Deliverable | Acceptance gate | Status |
| --- | --- | --- | --- |
| 0. Define the instrument | Research, units, assumptions, architecture, experiment plan | References traceable; static versus transient inverse tasks distinguished | Initial pass complete |
| 1. Executable modal reference | Analytical plate, damped point actuation, constrained frequency inverse, seeded diffusion, WAV and comparison export | Scaling, force balance, source phase, synthetic inverse, impossible-target residual, transport and audio tests; reproducible benchmark | Implemented; numerical consistency verified, no physical validation |
| 2. Establish numerical envelopes | Sweep grid, modal order, dt, damping, source placement, frequency and noise; raw field export and evaluation fixtures | Held-out frequencies; eigenvalue/reference checks; uncertainty across seeds; grid/time/modal convergence tables; regression thresholds tied to resolution | Next |
| 3. First interactive instrument | Rust desktop shell, custom drawing canvas, live target/result, worker cancellation, CPAL tone output and mute | No stale target results; sample-clock synchronization; audio callback has no allocation/locks; measured underruns; responsive input during solve; no placeholder controls | First live demo implemented; comprehensive deadline/underrun measurement remains |
| 4. GPU grains and field rendering | wgpu/WGSL kernels, CPU fallback, density/displacement/velocity views, real diagnostics | CPU/GPU field error bounds; statistical transport agreement; measured frame/step/transfer timing at 10k/100k/1m particles where viable | Planned |
| 5. Broader constrained inverse | Multiscale objectives, bounded continuous frequency/force/source refinement, coherent multi-source control, ranked alternatives | Beats finite-sweep and uniform baselines on held-out reachable targets; impossible targets retain disclosed residual; enforce power/force limits | Planned |
| 6. Transient response and sound input | Stable modal time integration, spectrum estimator, audio file decoding and microphone capture | Impulse/step/forced analytic comparisons; phase and beat tests; audio input calibration labels; resampling and alias tests; device recovery | Planned |
| 7. Calibrated granular regime | Small contact-reference implementation or independent DEM comparisons; measured diffusion fit and regime labels | Held-out trajectories and densities on a real fixture; collisions/friction checks; report deviations and valid amplitude/size ranges | Planned |
| 8. Composition through geometry | Timeline clips, layering, loops, continuous excitation schedules and WAV export | Deterministic offline replay; sample-accurate loop duration; continuous oscillator phase and parameter envelopes; compare transient particles with requested path | Basic captured-tone loop and WAV export implemented; layering and transient comparison remain |
| 9. Geometry and boundary expansion | Cached numerical modal bases for other supports/materials/shapes | Mesh refinement; orthogonality and rigid-body checks; comparison to reference eigenvalues and measured modes for each supported regime | Planned |
| 10. Temporal shape control | Optimize sequential excitation against evolving density or particle targets | Finite-time objective on unseen seeds; constrained force/time; compare steady-tone and greedy baselines; physical trials for any experimental claim | Research milestone |

The order after milestone 4 can change as experiments reveal bottlenecks. Physical calibration can proceed alongside interface work once numerical envelopes are documented. Arbitrary drawing reproduction, dense granular contact, acoustic levitation, and fully modeled radiated sound are not prerequisites for an honest first instrument.

## Milestone 2 experiment matrix

Keep plate and forces recorded. Vary modal orders `4,8,12,16`, grid resolutions `64,128,256` where cache limits permit, and time steps `dt_max, dt_max/2, dt_max/4`. Evaluate at eigenfrequencies, between resonances, and near a source node. Compare displacement fields separately from particle density; normalize only the latter. Track any lost distinctions from grid or mode truncation.

Use targets from a higher-order forward model, off-grid frequencies absent from the search candidates, perturbed/noisy targets, empty targets, concentrated targets, asymmetric drawings, and different aspect ratios. Evaluate in original coordinates; do not silently translate or rotate a target to improve the score. Add translation-invariant comparison only as an explicitly selected creative option.

For transport, compare continuum solutions or a finite-volume solver for `p_t=∇²(Kp)` with ensemble means and uncertainty from multiple seeds. Separate histogram noise from systematic error and incomplete mixing. Include constant diffusivity, smooth one-dimensional variation with known `1/K` equilibrium, and full plate fields. Only then set performance/accuracy budgets for the interactive mode.
