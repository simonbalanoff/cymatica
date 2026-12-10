use crate::{Result, positive, require};
use std::f64::consts::{PI, TAU};

#[derive(Debug, Clone, Copy)]
pub struct Plate {
    width: f64,
    height: f64,
    thickness: f64,
    young_modulus: f64,
    density: f64,
    poisson_ratio: f64,
    damping_ratio: f64,
}

impl Plate {
    pub fn new(
        dimensions_m: [f64; 3],
        young_modulus_pa: f64,
        density_kg_m3: f64,
        poisson_ratio: f64,
        damping_ratio: f64,
    ) -> Result<Self> {
        require(
            dimensions_m.iter().all(|&v| positive(v)),
            "Plate dimensions must be finite and positive",
        )?;
        require(
            positive(young_modulus_pa) && positive(density_kg_m3),
            "Elastic modulus and density must be finite and positive",
        )?;
        require(
            poisson_ratio.is_finite() && poisson_ratio > -1.0 && poisson_ratio < 0.5,
            "Poisson ratio must lie strictly between -1 and 0.5",
        )?;
        require(
            positive(damping_ratio) && damping_ratio < 1.0,
            "Damping ratio must lie strictly between 0 and 1",
        )?;
        require(
            dimensions_m[2] / dimensions_m[0].min(dimensions_m[1]) <= 0.05,
            "Reference model requires thickness / shortest edge <= 0.05",
        )?;
        let plate = Self {
            width: dimensions_m[0],
            height: dimensions_m[1],
            thickness: dimensions_m[2],
            young_modulus: young_modulus_pa,
            density: density_kg_m3,
            poisson_ratio,
            damping_ratio,
        };
        require(
            positive(plate.rigidity())
                && positive(plate.modal_mass())
                && positive(plate.frequency_scale()),
            "Plate parameters exceed numerical range",
        )?;
        Ok(plate)
    }

    pub fn reference() -> Self {
        Self::new([0.3, 0.24, 0.001], 69e9, 2700.0, 0.33, 0.01).unwrap()
    }

    pub fn dimensions(&self) -> [f64; 3] {
        [self.width, self.height, self.thickness]
    }
    pub fn young_modulus(&self) -> f64 {
        self.young_modulus
    }
    pub fn density(&self) -> f64 {
        self.density
    }
    pub fn poisson_ratio(&self) -> f64 {
        self.poisson_ratio
    }
    pub fn damping_ratio(&self) -> f64 {
        self.damping_ratio
    }

    pub fn rigidity(&self) -> f64 {
        self.young_modulus * self.thickness.powi(3) / (12.0 * (1.0 - self.poisson_ratio.powi(2)))
    }

    pub fn modal_mass(&self) -> f64 {
        self.density * self.thickness * self.width * self.height / 4.0
    }

    fn frequency_scale(&self) -> f64 {
        PI.powi(2) * (self.rigidity() / (self.density * self.thickness)).sqrt()
    }

    pub fn mode(&self, m: usize, n: usize) -> Result<Mode> {
        require(
            m > 0 && n > 0 && m <= 128 && n <= 128,
            "Mode indices must be in 1..=128",
        )?;
        let omega = self.frequency_scale()
            * ((m as f64 / self.width).powi(2) + (n as f64 / self.height).powi(2));
        require(
            positive(omega) && omega.powi(4).is_finite(),
            "Mode frequency exceeds numerical range",
        )?;
        Ok(Mode { m, n, omega })
    }

    pub fn modes(&self, order: usize) -> Result<Vec<Mode>> {
        require((1..=128).contains(&order), "Modal order must be in 1..=128")?;
        let mut modes = Vec::with_capacity(order * order);
        for m in 1..=order {
            for n in 1..=order {
                modes.push(self.mode(m, n)?);
            }
        }
        modes.sort_by(|a, b| {
            a.omega
                .total_cmp(&b.omega)
                .then(a.m.cmp(&b.m))
                .then(a.n.cmp(&b.n))
        });
        Ok(modes)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Mode {
    pub m: usize,
    pub n: usize,
    pub omega: f64,
}

impl Mode {
    pub fn frequency_hz(self) -> f64 {
        self.omega / TAU
    }

    pub fn shape(self, normalized_position: [f64; 2]) -> f64 {
        (PI * self.m as f64 * normalized_position[0]).sin()
            * (PI * self.n as f64 * normalized_position[1]).sin()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Source {
    position: [f64; 2],
    force_n: f64,
    phase_rad: f64,
}

impl Source {
    pub fn new(position: [f64; 2], force_n: f64, phase_rad: f64) -> Result<Self> {
        require(
            position
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
            "Source position must be within the normalized plate",
        )?;
        require(
            force_n.is_finite() && (0.0..=1000.0).contains(&force_n),
            "Peak source force must be in 0..=1000 newtons",
        )?;
        require(phase_rad.is_finite(), "Source phase must be finite")?;
        Ok(Self {
            position,
            force_n,
            phase_rad,
        })
    }

    pub fn reference() -> Self {
        Self::new([0.37, 0.43], 0.1, 0.0).unwrap()
    }
    pub fn position(self) -> [f64; 2] {
        self.position
    }
    pub fn force_n(self) -> f64 {
        self.force_n
    }
    pub fn phase_rad(self) -> f64 {
        self.phase_rad
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Phasor {
    pub re: f64,
    pub im: f64,
}

impl Phasor {
    pub fn norm_squared(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
}

pub fn modal_response(
    plate: &Plate,
    modes: &[Mode],
    frequency_hz: f64,
    sources: &[Source],
) -> Result<Vec<Phasor>> {
    require(
        positive(frequency_hz) && frequency_hz <= 100_000.0,
        "Drive frequency must be in (0, 100000] Hz",
    )?;
    require(
        !sources.is_empty() && sources.len() <= 64,
        "Supply 1..=64 coherent sources",
    )?;
    let omega = TAU * frequency_hz;
    let response: Vec<_> = modes
        .iter()
        .map(|mode| {
            let mut force = Phasor::default();
            for source in sources {
                let coupling = source.force_n * mode.shape(source.position);
                force.re += coupling * source.phase_rad.cos();
                force.im += coupling * source.phase_rad.sin();
            }
            let real = plate.modal_mass() * (mode.omega.powi(2) - omega.powi(2));
            let imag = plate.modal_mass() * 2.0 * plate.damping_ratio * mode.omega * omega;
            let denominator = real * real + imag * imag;
            Phasor {
                re: (force.re * real + force.im * imag) / denominator,
                im: (force.im * real - force.re * imag) / denominator,
            }
        })
        .collect();
    require(
        response
            .iter()
            .all(|v| v.re.is_finite() && v.im.is_finite()),
        "Modal response exceeds numerical range",
    )?;
    Ok(response)
}
