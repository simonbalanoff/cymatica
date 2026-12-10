# Research and feasibility

Research snapshot: 9 December 2026. This is an initial literature and implementation review, not a claim of an exhaustive survey or novel physics.

## What is feasible

A constrained inverse instrument is feasible: specify a plate, boundary conditions, actuator locations, force limits, a drive family, and a particle-transport approximation; optimize within that family and report the residual. It should be useful even when a target is impossible. An unconstrained promise that any drawing has a corresponding steady sound is unjustified.

The first experiment deliberately uses an exactly solvable plate. Boundary conditions are part of the instrument: simply supported edges do not represent the usual center-mounted, free-edged demonstration plate. We must introduce a suitable numerical eigenproblem and calibrate it before making claims about that apparatus.

## Evidence and implications

| Source | Relevant evidence | Consequence for Cymatica |
| --- | --- | --- |
| [Leissa, Vibration of Plates, NASA SP-160, 1969](https://ntrs.nasa.gov/citations/19700009156) | Catalog of plate eigenfrequencies, shapes, geometries, and supports. | Use established boundary-specific solutions and reference tables when extending geometry. |
| [Dumond et al., Simplified setup for the vibration study of plates with simply-supported boundary conditions, 2019](https://pmc.ncbi.nlm.nih.gov/articles/PMC6812332/) | Gives an experimental support arrangement and theoretical/experimental frequency comparisons. | A physical validation rig needs characterized supports; matching outline alone is insufficient. |
| [Arango and Reyes, Stochastic models for Chladni figures, 2016](https://doi.org/10.1017/S0013091515000139) | Studies nodal stability under stochastic transport, including drift and multiplicative noise. | Stochastic grain motion can be a defensible reduced model if its interpretation is explicit. |
| [Abramian et al., Chladni patterns explained by the space-dependent diffusion of bouncing grains, 2025](https://doi.org/10.1103/PhysRevResearch.7.L032001) | Membrane experiments support accumulation in regions of low diffusivity. | Explore variable diffusion; do not assert a universal deterministic force pulling grains onto nodes. Our coefficients are not taken from their experiment. |
| [Zhou et al., Controlling the motion of multiple objects on a Chladni plate, 2016](https://doi.org/10.1038/ncomms12764) | Demonstrates controlled motion using frequency-dependent displacement models. | Actuator-to-particle response and feedback deserve separate models from plate eigenmodes. |
| [Kopitca, Latifi, and Zhou, Programmable assembly of particles on a Chladni plate, 2021](https://doi.org/10.1126/sciadv.abi7716) | Demonstrates shape assembly using learned displacement fields and sequential excitation with vision feedback. | Time-varying control can exceed static nodal-pattern limits; do not claim arbitrary-shape assembly is new. |
| [Latifi, Wijaya, and Zhou, Motion of Heavy Particles on a Submerged Chladni Plate, 2019](https://doi.org/10.1103/PhysRevLett.122.184301) | Studies a liquid-coupled particle system with different transport. | Air, liquid, and particle properties cannot be hidden behind one universal sand model. |
| [van Gerner et al., Air-induced inverse Chladni patterns, 2011](https://doi.org/10.1017/jfm.2011.411) | Fine particles can collect at antinodes through air-mediated transport. | Antinodal accumulation is a distinct physical regime, not an inverse-design feature. |

“Inverse Chladni” in the transport literature can mean accumulation at antinodes; Cymatica's inverse task means inferring excitation from a target. These uses must stay distinct.

## Existing tools and the opportunity

[evoluteur/cymatics](https://github.com/evoluteur/cymatics) is a browser-based sound-to-pattern exploration with frequency playback and mode browsing. It is a useful interaction reference, not a validation reference for our mechanical model. No code was copied.

[ChladniSonify (Liu et al., May 2026 preprint)](https://arxiv.org/abs/2605.09846) describes classification of simulated Chladni patterns and mapping recognized classes to frequencies. Its reported results were not reproduced here. Recognition of known classes differs from optimizing a forward physical model against a new target with a quantified residual.

[FEniCS/DOLFINx's biharmonic example](https://docs.fenicsproject.org/dolfinx/main/python/demos/demo_biharmonic.html) demonstrates treatment of a fourth-order PDE and manufactured-solution verification. It is an offline reference candidate for numerical plate development, not a runtime dependency or a ready-made Chladni engine.

Cymatica's proposed distinction is an integrated creative workflow with explicit realizability limits, constrained actuator signals, calibrated transport, honest comparisons, and geometry-driven temporal composition. The present CLI establishes only the smallest part of that opportunity. No market-wide novelty claim is justified by this review.

## Hardest problems

1. **Reachability and identifiability.** Modes are constrained by supports and actuators; different drives can yield similar densities. Phase, degeneracy, scale, and finite resolution create ambiguities. Report alternative solutions, parameter bounds, and residuals rather than an allegedly unique answer.
2. **Grain transport.** Contact, lift-off, roughness, friction, collisions, and air determine behavior. A smooth proxy can be fast and differentiable but fit the wrong experiment. Compare a dilute stochastic model against measured trajectories and a small contact-based reference before increasing fidelity claims.
3. **Inverse cost.** Optimizing transient granular trajectories is noisy and expensive. Begin with deterministic equilibrium surrogates, then rerank through finite-time transport with repeated seeds. Add multiscale density/transport losses and bounded multi-start refinement before considering learned accelerators.
4. **Multiple frequencies and time scales.** Coherent sources at one frequency must interfere before squaring. Distinct tones contribute separate long-time averages only when beat averaging is justified. Transitions require modal dynamics and grain history; crossfading static pictures does not solve that problem.
5. **Real-time engineering.** Plate vibration lives at audio rate, grain transport at an independent stable step, and rendering at display rate. Optimization and GPU work must never block an audio callback.
6. **Validation.** A matched synthetic round trip proves internal consistency. It cannot establish a diffusion law, damping calibration, free-edge model, hardware timing, or correspondence with real sand.

## First physical validation study

Use a measured thin rectangular plate in a support fixture appropriate to the modeled boundary, a characterized force actuator, an accelerometer or scanning vibrometer, and overhead imaging. Record dimensions, mass, material assumptions, support details, actuator coupling, grain distribution and size, drive amplitude, camera scale, and acquisition timing.

First measure resonance curves and spatial responses without grains, fit damping on training frequencies, and evaluate held-out frequencies and positions. Then track dilute grains, estimate displacement statistics versus local measured vibration, and fit transport parameters on separate trials. Test unseen frequencies, force levels, and initial conditions. Compare density distributions and their evolution with uncertainty over repeated trials. Include unsupported/asymmetric target patterns and time/force budgets. Publicly record raw data, calibration, code revision, and all failures. Dense sand, arbitrary geometries, and arbitrary-shape assembly require further studies.
