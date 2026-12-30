use keyring::Entry;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SecretError {
    #[error(transparent)]
    Keyring(#[from] keyring::Error),
}

pub fn store_secret(service: &str, account: &str, secret: &str) -> Result<(), SecretError> {
    let entry = Entry::new(service, account)?;
    entry.set_password(secret)?;
    Ok(())
}

pub fn load_secret(service: &str, account: &str) -> Result<Option<String>, SecretError> {
    let entry = Entry::new(service, account)?;
    match entry.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}