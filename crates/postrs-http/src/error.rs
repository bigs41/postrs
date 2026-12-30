use thiserror::Error;

#[derive(Debug, Error)]
pub enum HttpError {
    #[error(transparent)]
    Reqwest(#[from] reqwest::Error),
    #[error(transparent)]
    Script(#[from] postrs_script::ScriptError),
    #[error("{0}")]
    Message(String),
}