use thiserror::Error;

#[derive(Error, Debug)]
pub enum TfocusError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Failed to parse terraform file: {0}")]
    ParseError(String),

    #[error("Terraform command failed: {0}")]
    TerraformError(String),

    #[error("No terraform files found in directory")]
    NoTerraformFiles,

    #[error("Failed to execute terraform command: {0}")]
    CommandExecutionError(String),
}

pub type Result<T> = std::result::Result<T, TfocusError>;
