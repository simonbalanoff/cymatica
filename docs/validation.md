# Validation and performance

## Reproduce the foundation

```sh
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline
cargo test --offline --release
cargo run --offline --release -- demo output/validation
python3 scripts/validate_artifacts.py output/validation
cargo bench --offline --bench reference
```

Use a new output directory. Generated artifacts live under ignored `output/`; code, tests, and benchmark procedures are versioned. Record `git rev-parse HEAD` and whether the tree is dirty, `rustc -Vv`, `cargo -V`, operating system, CPU/GPU, power mode, memory, and competing workload when publishing measurements. Compiler and libm differences may change floating-point details; the seed guarantees repeatable paths within the same build/platform, not cross-platform bit identity.

## What the automated tests establish

- Independently known dimensionless modal frequencies and modal mass, material/size/thickness scaling, nodal boundaries, and discrete orthogonality.
- Quadratic convergence of a finite-difference biharmonic eigenvalue toward the analytical plate eigenvalue.
- Complex oscillator force balance, resonant amplitude/phase, coherent cancellation, nodal source coupling, force linearity, and quadratic diffusion scaling.
- Low-frequency displacement convergence for the specific retained-mode comparison in the test. This does not establish accuracy for every frequency in the CLI search.
- Identity/disjoint/partial-overlap density losses, exact recovery of a same-model synthetic frequency, and nonzero residual for a concentrated target outside the candidate family.
- Interpolation, fixed-seed particle replay, conservation of particle count, reflecting bounds, explicit rejection of oversized steps, and approximate accumulation toward a known variable-diffusion equilibrium.
- Oscillator phase continuity across unequal blocks, direct spectral amplitude checks, Nyquist rejection, PCM header/length, and silent WAV endpoints.
- PGM parsing/normalization/round trips, invalid inputs, CLI artifacts, and refusal to overwrite existing experiment directories.

Tests do not establish experimental plate accuracy, a calibrated grain law, convergence over the entire parameter domain, live audio deadlines, or GPU performance. The same-model inverse test intentionally contains no independent physical evidence.

The optional live instrument adds drawing, cached inverse, sequencing, stereo processing, and export tests. Run `cargo test --offline --features live` to include the native UI pointer and audio-publication tests. See [live-demo.md](live-demo.md) for the window smoke test and silent hardware callback check. GPU window rendering does not imply GPU particle simulation.

The SVG applies square-root intensity and separate peak scaling to make sparse density visible. Quantitative scoring happens on normalized numerical densities before display. PGM files quantize peak-scaled values to 16 bits. Particle loss uses an unsmoothed histogram and thus includes substantial sampling error when cells outnumber local grains. Avoid interpreting a display's visual similarity as a quantitative result.

## Initial measured run

Local measurement on macOS 26.6.2, ARM64, Rust/Cargo 1.99.1, optimized Cargo bench profile. The working tree was uncommitted during this initial run. Exact CPU model and power mode were not captured; these numbers are local observations, not hardware-comparative or real-time guarantees.

| Workload | Median ms | p95 ms |
| --- | ---: | ---: |
| 64-mode field, 64 × 64 cells | 0.322042 | 0.336625 |
| Default inverse, 236 candidates | 31.705042 | 32.110625 |
| 12,000 grains, one step | 0.435541 | 0.439458 |
| Oscillator, 256 frames | 0.002625 | 0.003042 |

Each measurement has one warmup and 11 timed samples. Median is the sixth sorted sample; p95 uses the nearest-rank eleventh sample. These short samples have timer and scheduler noise. The field cache is built outside timed sections. Field and inverse timings include their allocations; particle initialization is excluded. Particle positions and oscillator phase evolve across samples. The tiny audio workload measures synthesis only, not a device callback or latency. `std::hint::black_box` prevents discarding results. No CI wall-clock thresholds are asserted.

The initial default demo recovered `487.353451479494 Hz` from its synthetic target, with equilibrium squared Hellinger loss below printed precision, uniform loss approximately `0.051004`, and finite-time particle loss approximately `0.102688` after five simulated seconds. That difference is expected evidence that finite-time grains and equilibrium scoring are separate quantities; it is not a claim of convergence after five seconds.

The harness prints JSON Lines for reproducible capture. Repeat benchmarks on an idle machine and report distributions before drawing optimization conclusions. Add larger workloads and end-to-end input/solver/render/audio measurements only as those implementations exist. The next optimization decision should follow milestone 2 accuracy envelopes so speed is not purchased by silently changing the problem.
