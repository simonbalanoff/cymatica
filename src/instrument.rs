use crate::grid::{Diffusion, Grid, ModalGrid};
use crate::inverse::{Candidate, Search, hellinger_squared};
use crate::plate::Source;
use crate::{Result, require};

#[derive(Clone)]
pub struct Drawing {
    size: usize,
    values: Vec<f64>,
}

impl Drawing {
    pub fn new(size: usize) -> Result<Self> {
        require(
            (32..=256).contains(&size),
            "Drawing size must be in 32..=256",
        )?;
        Ok(Self {
            size,
            values: vec![0.0; size * size],
        })
    }

    pub fn clear(&mut self) {
        self.values.fill(0.0);
    }
    pub fn values(&self) -> &[f64] {
        &self.values
    }
    pub fn size(&self) -> usize {
        self.size
    }

    pub fn grid(&self) -> Result<Grid> {
        Grid::new(self.size, self.size, self.values.clone())?.normalized()
    }

    pub fn stroke(
        &mut self,
        from: [f64; 2],
        to: [f64; 2],
        radius: f64,
        erase: bool,
    ) -> Result<bool> {
        require(
            from.iter()
                .chain(&to)
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
            "Stroke must stay within the drawing",
        )?;
        require(
            radius.is_finite() && (0.005..=0.2).contains(&radius),
            "Brush radius must be in 0.005..=0.2",
        )?;
        let delta = [to[0] - from[0], to[1] - from[1]];
        let length_squared = delta[0].powi(2) + delta[1].powi(2);
        let mut changed = false;
        for y in 0..self.size {
            for x in 0..self.size {
                let p = [
                    (x as f64 + 0.5) / self.size as f64,
                    (y as f64 + 0.5) / self.size as f64,
                ];
                let t = if length_squared > 0.0 {
                    (((p[0] - from[0]) * delta[0] + (p[1] - from[1]) * delta[1]) / length_squared)
                        .clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let distance = (p[0] - from[0] - t * delta[0]).hypot(p[1] - from[1] - t * delta[1]);
                let coverage = ((radius - distance) * self.size as f64 + 0.5).clamp(0.0, 1.0);
                let value = &mut self.values[y * self.size + x];
                let previous = *value;
                if erase {
                    *value *= 1.0 - coverage;
                } else {
                    *value = value.max(coverage);
                }
                changed |= *value != previous;
            }
        }
        Ok(changed)
    }
}

pub struct Catalog {
    dimensions: [usize; 2],
    frequencies: Vec<f64>,
    square_roots: Vec<Vec<f64>>,
}

pub struct Match {
    pub best: Candidate,
    pub uniform_loss: f64,
    pub candidates: usize,
}

impl Catalog {
    pub fn new(
        model: &ModalGrid,
        source: Source,
        diffusion: Diffusion,
        search: Search,
    ) -> Result<Self> {
        let frequencies = search.candidates(model)?;
        let square_roots = frequencies
            .iter()
            .map(|&frequency| {
                let field = model.field(frequency, &[source], diffusion)?;
                Ok(field
                    .equilibrium
                    .values()
                    .iter()
                    .map(|v| v.sqrt())
                    .collect())
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            dimensions: model.dimensions(),
            frequencies,
            square_roots,
        })
    }

    pub fn match_target(&self, target: &Grid) -> Result<Match> {
        require(
            self.dimensions == [target.width(), target.height()],
            "Target and catalog dimensions must match",
        )?;
        let target = target.normalized()?;
        let roots: Vec<f64> = target.values().iter().map(|v| v.sqrt()).collect();
        let mut best = Candidate {
            frequency_hz: self.frequencies[0],
            loss: f64::INFINITY,
        };
        for (&frequency_hz, candidate) in self.frequencies.iter().zip(&self.square_roots) {
            let loss = (0.5
                * roots
                    .iter()
                    .zip(candidate)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f64>())
            .clamp(0.0, 1.0);
            if loss < best.loss {
                best = Candidate { frequency_hz, loss };
            }
        }
        let uniform = Grid::new(target.width(), target.height(), vec![1.0; roots.len()])?;
        Ok(Match {
            best,
            uniform_loss: hellinger_squared(&target, &uniform)?,
            candidates: self.frequencies.len(),
        })
    }
}
