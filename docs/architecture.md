# Architecture and technology decisions

Status: the CPU Rust library, CLI, exports, tests, benchmark harness, and first native drawing/soundscape demo are implemented. The optional live feature integrates egui/eframe, wgpu window rendering, and CPAL. Physics and particle stepping remain on CPU. See [the live demo design](live-demo.md) for implemented concurrency and audio behavior; the broader runtime below remains a direction for development.

## Technology comparison

| Approach | Strengths for this project | Costs and limits | Decision |
| --- | --- | --- | --- |
| Rust, wgpu, egui/eframe, CPAL | Native control of memory and callbacks; portable graphics/compute; one language for models and application | GPU synchronization and audio still require careful engineering; UI needs substantial custom drawing; dependency growth | Selected direction, begin with dependency-free Rust core |
| C++ with Qt and Metal/Vulkan or JUCE | Mature DSP ecosystem, direct platform APIs, established desktop UI | More memory/lifetime hazards, build and packaging complexity; framework licensing/distribution choices | Viable alternative if plugin hosting or mature DAW integration becomes central |
| Swift, SwiftUI, Metal, CoreAudio | Strong macOS integration and direct Apple GPU access | Apple-specific shell and GPU implementation; cross-platform work would be substantial | Prefer portable core and graphics abstraction |
| TypeScript, WebGPU, Web Audio, Rust/Wasm | Easy distribution and fast UI iteration; capable drawing and compute | Browser scheduling and device constraints; worker/worklet boundaries; less predictable low-latency integration | Possible later viewer, not initial reference or desktop audio architecture |
| Python with NumPy/SciPy/FEniCS | Excellent offline numerical work and independent cross-checks | Runtime, packaging and real-time constraints; would obscure low-level algorithms if used for all work | Use selectively for external validation and analysis |

[wgpu](https://wgpu.rs/) provides native Metal, Vulkan, and DirectX backends with WGSL shader portability. [egui](https://github.com/emilk/egui) provides a portable immediate-mode shell that can host a custom canvas. [CPAL](https://github.com/RustAudio/cpal) exposes device streams including CoreAudio on macOS, WASAPI on Windows, and Linux backends. Recheck versions, minimum operating systems, licenses, and build dependencies when integrating; none is required to run this foundation.

Rust was chosen for explicit memory ownership, predictable native execution, portable numerical code, and manageable audio/render boundaries. Performance superiority over C++ or other stacks has not been measured. The initial core deliberately has no BLAS, FFT, optimizer, or physics dependencies: analytical modes, phasors, search, diffusion, and synthesis are short enough to implement and verify directly. Later use established sparse eigensolvers and FFT implementations where their correctness and maintenance value outweigh writing replacements.

## Current boundaries

| Module | Responsibility |
| --- | --- |
| `plate` | Validated SI plate parameters, modes, sources, damped complex response |
| `grid` | Sampled nonnegative fields, cached modal basis, diffusion and equilibrium prediction |
| `inverse` | Frequency candidates, density loss, deterministic ranking and baseline |
| `particles` | Seeded stochastic trajectories, step constraint, density histogram |
| `audio` | Block-continuous oscillator and streaming PCM WAV writer |
| `output` | Density image import/export and static comparison artifact |
| binary | Fixed reference experiment orchestration and metadata |

Modules share only ordinary numerical data. There is no global engine singleton, UI state inside physics, or device dependency in the solver. A single crate is adequate until separate dependency or deployment boundaries justify a workspace.

The modal basis is mode-major `f64` storage. Field evaluation accumulates contiguous slices rather than recomputing trigonometric functions per candidate. At `64 × 64` cells and 64 modes the basis occupies 2 MiB. A 128 MiB cache cap prevents accidental oversized allocations. Candidate field evaluations allocate scratch vectors today; that is acceptable off the audio thread and is a measured optimization opportunity. No claims of allocation-free simulation or GPU acceleration are made.

## Numerical strategy

Analytical rectangular modes provide an exact spectral reference under explicit supports. A full biharmonic finite-difference solver would introduce stencil, boundary, time-step, and eigenvalue errors simultaneously. A contact-based granular simulator would add friction and collision calibration before the inverse task can be evaluated. Those are useful later references, not prerequisites for this first executable.

Retain the analytical basis as a permanent regression fixture. For general geometries compare finite elements, a boundary-aware finite-difference eigenproblem, and Rayleigh–Ritz bases. Use offline sparse eigensolutions cached by geometry/material/support configuration; a modal reduced-order runtime then remains viable. A membrane approximation must be labeled as a separate instrument. Free plate boundaries require proper moment and shear conditions and rigid-body modes, not swapped sine/cosine formulas.

The first inverse strategy is exhaustive bounded frequency enumeration. It is deterministic and globally verifiable over the declared candidate set. Next add continuous local refinement from several candidates, with evaluations on held-out frequency and grid targets. For several actuator coefficients use analytic derivatives or automatic differentiation of the reduced surrogate, constrained by force, power, bandwidth and regularization. Compare multiscale Hellinger, distance-field, and transport losses on deliberately impossible targets. For transient control, use finite-horizon sequences, common random numbers for optimization, and unseen seeds for evaluation. Neural prediction is an optional accelerator after validated data exists.

## Planned runtime and ownership

```mermaid
flowchart LR
    U[Drawing and controls] --> C[Versioned commands]
    C --> W[Simulation and inverse worker]
    W --> S[Latest completed snapshot]
    S --> R[GPU canvas and diagnostics]
    W --> P[Bounded excitation schedule]
    P --> A[Audio callback and sample clock]
    A --> O[Audio device]
    A --> T[Timing telemetry]
    T --> R
```

The audio sample clock will be authoritative for playback. A preallocated bounded single-producer/single-consumer path carries excitation schedules to the callback; it must never wait on optimization or rendering. The callback synthesizes from approved immutable parameters and publishes minimal counters. Recording/export and spectrum analysis run elsewhere. Overrun, underrun, stale-snapshot, and dropped-work counters must be visible during development and reproducible in tests.

The worker will own simulation state, process fixed simulation steps, and cancel stale inverse requests by generation ID. UI changes update a target version; results from older versions are discarded. The GPU may keep large particle buffers resident and expose only completed render snapshots or small diagnostics. It does not belong in the audio deadline path.

Implement a CPU `f64` oracle before WGSL `f32` kernels. Compare fields and statistical trajectories, not bit-identical random paths across devices. Profile transfer and synchronization cost at representative scales before moving work. Small modal responses and audio synthesis can remain on CPU even when grains render or step on GPU.

## Creative workspace direction

Use one dominant plate canvas with drawing and exploration modes, a restrained material/actuator inspector, target/result comparison, spectrum, and a collapsible timeline. Scientific model labels and match residuals stay accessible. Target density and simulated grains must be visually distinguishable. A composition clip should store target, instrument configuration, solved excitation, solver provenance, and validity of cached results. Physical excitation and optional musical processing must use separate signals and exports.

Do not populate controls with inactive placeholder behavior. The CLI's SVG is a research comparison; the optional native live workspace provides drawing, live audition, steady grain previews, and a basic captured-geometry loop. It does not implement the full composition architecture.
