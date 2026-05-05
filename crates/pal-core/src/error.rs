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
}
