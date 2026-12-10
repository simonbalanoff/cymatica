use crate::grid::{Diffusion, Grid, ModalGrid};
use crate::plate::Source;
use crate::{Result, positive, require};

pub fn hellinger_squared(a: &Grid, b: &Grid) -> Result<f64> {
    require(
        a.width() == b.width() && a.height() == b.height(),
        "Density dimensions must match",
    )?;
    let a = a.normalized()?;
    let b = b.normalized()?;
    Ok((0.5
        * a.values()
            .iter()
            .zip(b.values())
            .map(|(p, q)| (p.sqrt() - q.sqrt()).powi(2))
            .sum::<f64>())
    .clamp(0.0, 1.0))
}

#[derive(Debug, Clone, Copy)]
pub struct Search {
    pub minimum_hz: f64,
    pub maximum_hz: f64,
    pub uniform_samples: usize,
}

impl Search {
    pub fn reference() -> Self {
        Self {
            minimum_hz: 40.0,
            maximum_hz: 2000.0,
            uniform_samples: 197,
        }
    }

    pub fn candidates(self, model: &ModalGrid) -> Result<Vec<f64>> {
        require(
            positive(self.minimum_hz)
                && self.maximum_hz.is_finite()
                && self.maximum_hz > self.minimum_hz
                && self.maximum_hz <= 100_000.0,
            "Search bounds must satisfy 0 < minimum < maximum <= 100000 Hz",
        )?;
        require(
            (2..=10000).contains(&self.uniform_samples),
            "Uniform samples must be in 2..=10000",
        )?;
        let mut frequencies: Vec<_> = (0..self.uniform_samples)
            .map(|i| {
                self.minimum_hz
                    + (self.maximum_hz - self.minimum_hz) * i as f64
                        / (self.uniform_samples - 1) as f64
            })
            .collect();
        frequencies.extend(
            model
                .modes()
                .iter()
                .map(|m| m.frequency_hz())
                .filter(|f| *f >= self.minimum_hz && *f <= self.maximum_hz),
        );
        frequencies.sort_by(f64::total_cmp);
        frequencies.dedup_by(|a, b| (*a - *b).abs() <= 1e-9);
        Ok(frequencies)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Candidate {
    pub frequency_hz: f64,
    pub loss: f64,
}

pub struct Solution {
    pub best: Candidate,
    pub ranking: Vec<Candidate>,
    pub uniform_loss: f64,
}

pub fn solve(
    model: &ModalGrid,
    target: &Grid,
    sources: &[Source],
    diffusion: Diffusion,
    search: Search,
) -> Result<Solution> {
    require(
        model.dimensions() == [target.width(), target.height()],
        "Target resolution must equal model resolution",
    )?;
    require(
        sources
            .iter()
            .any(|s| s.force_n() > 0.0 && s.position().iter().all(|&v| v > 0.0 && v < 1.0)),
        "Inverse search needs at least one nonzero interior actuator",
    )?;
    let target = target.normalized()?;
    let uniform = Grid::new(
        target.width(),
        target.height(),
        vec![1.0; target.values().len()],
    )?;
    let uniform_loss = hellinger_squared(&target, &uniform)?;
    let mut ranking = Vec::new();
    for frequency_hz in search.candidates(model)? {
        let field = model.field(frequency_hz, sources, diffusion)?;
        ranking.push(Candidate {
            frequency_hz,
            loss: hellinger_squared(&target, &field.equilibrium)?,
        });
    }
    ranking.sort_by(|a, b| {
        a.loss
            .total_cmp(&b.loss)
            .then(a.frequency_hz.total_cmp(&b.frequency_hz))
    });
    Ok(Solution {
        best: ranking[0],
        ranking,
        uniform_loss,
    })
}
