use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error("{entity} name must not be empty")]
    EmptyName { entity: &'static str },
    #[error("max_fps must be greater than 0")]
    InvalidMaxFps,
    #[error("palette must define at least one non-empty foreground or background sequence")]
    EmptyPalette,
    #[error("color pack must reference at least one palette source")]
    EmptyColorPackSource,
    #[error("{label} has invalid bounds (min={min}, max={max})")]
    InvalidRange { label: String, min: u16, max: u16 },
    #[error("randomizer profile action pool must not be empty")]
    EmptyRandomizerActionPool,
    #[error("randomizer profile interval range must be >= 1")]
    InvalidRandomizerInterval,
}
