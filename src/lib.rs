pub mod audio;
pub mod grid;
pub mod instrument;
pub mod inverse;
pub mod music;
pub mod output;
pub mod particles;
pub mod plate;
pub mod sand;
pub mod soundscape;
pub mod world;

use std::fmt::{Display, Formatter};

#[derive(Debug, Clone, PartialEq)]
pub struct Error(pub String);

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn require(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(Error(message.into()))
    }
}

pub(crate) fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}
