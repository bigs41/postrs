//! Authentication helpers (JWT encoding, secret storage hooks).

mod secrets;
pub use secrets::{load_secret, store_secret, SecretError};

use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use postrs_core::AuthConfig;
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error(transparent)]
    Jwt(#[from] jsonwebtoken::errors::Error),
}

pub fn merge_auth_into_headers(config: &AuthConfig, headers: &mut Vec<postrs_core::HeaderEntry>) {
    let mut c = config.clone();
    c.apply_to_headers(headers);
}

#[derive(Serialize)]
struct Claims<'a> {
    sub: &'a str,
    exp: usize,
}

pub fn encode_jwt_hs256(subject: &str, secret: &str, exp_unix: usize) -> Result<String, AuthError> {
    let claims = Claims {
        sub: subject,
        exp: exp_unix,
    };
    let token = encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )?;
    Ok(token)
}