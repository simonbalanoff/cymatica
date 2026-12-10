use crate::plate::{Mode, Plate, Source, modal_response};
use crate::{Result, positive, require};
use std::f64::consts::TAU;

#[derive(Debug, Clone)]
pub struct Grid {
    width: usize,
    height: usize,
    values: Vec<f64>,
}

impl Grid {
    pub fn new(width: usize, height: usize, values: Vec<f64>) -> Result<Self> {
        require(
            (2..=1024).contains(&width) && (2..=1024).contains(&height),
            "Grid dimensions must be in 2..=1024",
        )?;
        require(
            values.len() == width * height && values.iter().all(|v| v.is_finite() && *v >= 0.0),
            "Grid must contain finite nonnegative values with matching dimensions",
        )?;
        Ok(Self {
            width,
            height,
            values,
        })
    }

    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }
    pub fn values(&self) -> &[f64] {
        &self.values
    }

    pub fn normalized(&self) -> Result<Self> {
        let sum: f64 = self.values.iter().sum();
        require(
            positive(sum),
            "Density must have finite positive total mass",
        )?;
        Self::new(
            self.width,
            self.height,
            self.values.iter().map(|v| v / sum).collect(),
        )
    }

    pub fn sample(&self, position: [f64; 2]) -> f64 {
        let x = (position[0] * self.width as f64 - 0.5).clamp(0.0, (self.width - 1) as f64);
        let y = (position[1] * self.height as f64 - 0.5).clamp(0.0, (self.height - 1) as f64);
        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let tx = x - x0 as f64;
        let ty = y - y0 as f64;
        let top =
            self.values[y0 * self.width + x0] * (1.0 - tx) + self.values[y0 * self.width + x1] * tx;
        let bottom =
            self.values[y1 * self.width + x0] * (1.0 - tx) + self.values[y1 * self.width + x1] * tx;
        top * (1.0 - ty) + bottom * ty
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Diffusion {
    floor_m2_s: f64,
    velocity_scale_s: f64,
}

impl Diffusion {
    pub fn new(floor_m2_s: f64, velocity_scale_s: f64) -> Result<Self> {
        require(
            positive(floor_m2_s) && positive(velocity_scale_s),
            "Diffusion coefficients must be finite and positive",
        )?;
        Ok(Self {
            floor_m2_s,
            velocity_scale_s,
        })
    }

    pub fn reference() -> Self {
        Self::new(1e-6, 0.04).unwrap()
    }
    pub fn floor_m2_s(self) -> f64 {
        self.floor_m2_s
    }
    pub fn velocity_scale_s(self) -> f64 {
        self.velocity_scale_s
    }
}

pub struct ModalGrid {
    plate: Plate,
    modes: Vec<Mode>,
    width: usize,
    height: usize,
    basis: Vec<f64>,
}

pub struct Field {
    pub displacement_rms_m: Grid,
    pub diffusivity_m2_s: Grid,
    pub equilibrium: Grid,
}

impl ModalGrid {
    pub fn new(plate: Plate, order: usize, width: usize, height: usize) -> Result<Self> {
        require(
            (2..=1024).contains(&width) && (2..=1024).contains(&height),
            "Grid dimensions must be in 2..=1024",
        )?;
        let modes = plate.modes(order)?;
        require(
            width >= 4 * order && height >= 4 * order,
            "Use at least four cells per highest modal half-wave on each axis",
        )?;
        require(
            modes.len() * width * height <= 16_777_216,
            "Modal basis exceeds the 128 MiB reference memory limit",
        )?;
        let mut basis = Vec::with_capacity(modes.len() * width * height);
        for mode in &modes {
            for y in 0..height {
                for x in 0..width {
                    basis.push(mode.shape([
                        (x as f64 + 0.5) / width as f64,
                        (y as f64 + 0.5) / height as f64,
                    ]));
                }
            }
        }
        Ok(Self {
            plate,
            modes,
            width,
            height,
            basis,
        })
    }

    pub fn plate(&self) -> Plate {
        self.plate
    }
    pub fn modes(&self) -> &[Mode] {
        &self.modes
    }
    pub fn dimensions(&self) -> [usize; 2] {
        [self.width, self.height]
    }

    pub fn field(
        &self,
        frequency_hz: f64,
        sources: &[Source],
        diffusion: Diffusion,
    ) -> Result<Field> {
        let response = modal_response(&self.plate, &self.modes, frequency_hz, sources)?;
        let cells = self.width * self.height;
        let mut real = vec![0.0; cells];
        let mut imag = vec![0.0; cells];
        for (mode_index, coefficient) in response.iter().enumerate() {
            let shape = &self.basis[mode_index * cells..(mode_index + 1) * cells];
            for ((r, i), &s) in real.iter_mut().zip(&mut imag).zip(shape) {
                *r += coefficient.re * s;
                *i += coefficient.im * s;
            }
        }
        let rms_squared: Vec<f64> = real
            .iter()
            .zip(&imag)
            .map(|(r, i)| (r * r + i * i) / 2.0)
            .collect();
        let diffusivity: Vec<f64> = rms_squared
            .iter()
            .map(|v| {
                diffusion.floor_m2_s + diffusion.velocity_scale_s * (TAU * frequency_hz).powi(2) * v
            })
            .collect();
        let equilibrium = Grid::new(
            self.width,
            self.height,
            diffusivity.iter().map(|v| 1.0 / v).collect(),
        )?
        .normalized()?;
        Ok(Field {
            displacement_rms_m: Grid::new(
                self.width,
                self.height,
                rms_squared.iter().map(|v| v.sqrt()).collect(),
            )?,
            diffusivity_m2_s: Grid::new(self.width, self.height, diffusivity)?,
            equilibrium,
        })
    }
}
