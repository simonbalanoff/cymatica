use crate::grid::Grid;
use crate::{Result, positive, require};
use std::f64::consts::TAU;

struct Random(u64);

impl Random {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^= z >> 31;
        ((z >> 11) as f64 + 0.5) / 9_007_199_254_740_992.0
    }

    fn normal_pair(&mut self) -> [f64; 2] {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        let angle = TAU * self.uniform();
        [radius * angle.cos(), radius * angle.sin()]
    }
}

pub struct Particles {
    positions: Vec<[f64; 2]>,
    random: Random,
}

impl Particles {
    pub fn uniform(count: usize, seed: u64) -> Result<Self> {
        require(
            (1..=1_000_000).contains(&count),
            "Particle count must be in 1..=1000000",
        )?;
        let mut random = Random(seed);
        let positions = (0..count)
            .map(|_| [random.uniform(), random.uniform()])
            .collect();
        Ok(Self { positions, random })
    }

    pub fn positions(&self) -> &[[f64; 2]] {
        &self.positions
    }

    pub fn maximum_step_s(diffusivity: &Grid, dimensions_m: [f64; 2]) -> Result<f64> {
        require(
            dimensions_m.iter().all(|&v| positive(v)),
            "Particle domain dimensions must be finite and positive",
        )?;
        let maximum = diffusivity.values().iter().copied().fold(0.0, f64::max);
        require(
            positive(maximum) && diffusivity.values().iter().all(|&v| v > 0.0),
            "Diffusivity must be strictly positive",
        )?;
        let cell = (dimensions_m[0] / diffusivity.width() as f64)
            .min(dimensions_m[1] / diffusivity.height() as f64);
        let step = (0.25 * cell).powi(2) / (2.0 * maximum);
        require(positive(step), "Particle time step exceeds numerical range")?;
        Ok(step)
    }

    pub fn step(&mut self, diffusivity: &Grid, dimensions_m: [f64; 2], dt_s: f64) -> Result<()> {
        let maximum_step = Self::maximum_step_s(diffusivity, dimensions_m)?;
        require(
            positive(dt_s) && dt_s <= maximum_step * (1.0 + 1e-12),
            "Particle step exceeds the quarter-cell RMS displacement limit",
        )?;
        for position in &mut self.positions {
            let distance = (2.0 * diffusivity.sample(*position) * dt_s).sqrt();
            let noise = self.random.normal_pair();
            for axis in 0..2 {
                position[axis] =
                    reflect(position[axis] + distance * noise[axis] / dimensions_m[axis]);
            }
        }
        Ok(())
    }

    pub fn histogram(&self, width: usize, height: usize) -> Result<Grid> {
        require(
            (2..=1024).contains(&width) && (2..=1024).contains(&height),
            "Histogram dimensions must be in 2..=1024",
        )?;
        let mut values = vec![0.0; width * height];
        for p in &self.positions {
            let x = ((p[0] * width as f64) as usize).min(width - 1);
            let y = ((p[1] * height as f64) as usize).min(height - 1);
            values[y * width + x] += 1.0;
        }
        Grid::new(width, height, values)?.normalized()
    }
}

fn reflect(value: f64) -> f64 {
    let folded = value.rem_euclid(2.0);
    if folded <= 1.0 { folded } else { 2.0 - folded }
}
