# Physics references

Cymatica started with experiments in matching a target sand density to a vibrating plate's response. That work remains in the reference CLI. The desktop instrument uses a simpler artistic model and a musical mapping of the grains.

## Plate vibration

- Arthur W. Leissa, [*Vibration of Plates*](https://ntrs.nasa.gov/citations/19700009156), NASA SP-160, 1969. A reference for mode shapes and frequencies under different geometries and supports.
- Patrick Dumond et al., [*Simplified setup for the vibration study of plates with simply-supported boundary conditions*](https://pubmed.ncbi.nlm.nih.gov/31667109/), 2019. An experimental support arrangement relevant to the boundary conditions used by the reference model.

The CLI uses analytical modes for a simply supported rectangle. Those conditions differ from a typical center-mounted demonstration plate with free edges. Matching a real apparatus would require its supports, coupling, material properties, and damping to be measured.

## Grain transport

- Jaime Arango and Carlos Reyes, [*Stochastic Models for Chladni Figures*](https://doi.org/10.1017/S0013091515000139), 2016. A stochastic description of particle motion and nodal stability.
- Anaïs Abramian et al., [*Chladni patterns explained by the space-dependent diffusion of bouncing grains*](https://doi.org/10.1103/PhysRevResearch.7.L032001), 2025. Membrane experiments in which grains accumulate where diffusivity is low.

These studies motivate investigating variable diffusion in the reference engine. Its current coefficients are illustrative, not fitted to either experiment. The desktop model instead moves grains along a synthetic field for visual and musical use.

## Shape control and sonification

- Artur Kopitca, Kourosh Latifi, and Quan Zhou, [*Programmable assembly of particles on a Chladni plate*](https://doi.org/10.1126/sciadv.abi7716), 2021. Shape formation using time-varying vibration fields and feedback from particle motion.
- Yakun Liu et al., [*ChladniSonify: A Visual-Acoustic Mapping Method for Chladni Patterns in New Media Art Creation*](https://arxiv.org/abs/2605.09846), 2026 preprint. Pattern classification followed by a mapping to sound frequencies.

Those are different tasks from the CLI's finite search over steady excitation frequencies. The present desktop app uses angular density profiles to choose notes directly; it does not use a classifier or a learned controller.

## What remains untested physically

Neither model has been calibrated against a real plate and sand fixture. A useful next experiment would first compare measured resonances and displacement fields with the plate model, then track dilute grains under held-out frequencies and force levels. Grain collisions, friction, air motion, and acoustic radiation would need separate treatment before drawing conclusions about denser sand or real sound output.
