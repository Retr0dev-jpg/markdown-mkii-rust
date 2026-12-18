use serde::{Serialize, Serializer, ser::SerializeStruct};

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the note does not exist")]
    NotFound,
    #[error("the note changed after it was opened")]
    Conflict,
    #[error("protected notes are locked")]
    Locked,
    #[error("the password or the code is wrong")]
    WrongSecret,
    #[error("the password is too short")]
    WeakPassword,
    #[error("a password already exists")]
    VaultExists,
    #[error("no password has been set")]
    NoVault,
    #[error("the hint gives the password away")]
    HintReveals,
    #[error("the encrypted data is damaged")]
    Damaged,
    #[error("the file is not an archive this version can read")]
    Unsupported,
    #[error("the file is too large")]
    TooLarge,
    /// Windows Hello or the biometrics of Android refused, or were cancelled.
    #[error("{0}")]
    Device(String),
    /// The server of the releases did not answer, or not as expected.
    #[error("{0}")]
    Network(String),
    /// A new version could not be installed.
    #[error("{0}")]
    Update(String),
    #[error("{0}")]
    Invalid(String),
    #[error("database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

impl Error {
    /// Stable identifier the interface translates.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotFound => "not_found",
            Error::Conflict => "conflict",
            Error::Locked => "locked",
            Error::WrongSecret => "wrong_secret",
            Error::WeakPassword => "weak_password",
            Error::VaultExists => "vault_exists",
            Error::NoVault => "no_vault",
            Error::HintReveals => "hint_reveals",
            Error::Damaged => "damaged",
            Error::Unsupported => "unsupported",
            Error::TooLarge => "too_large",
            Error::Device(_) => "device",
            Error::Network(_) => "network",
            Error::Update(_) => "update",
            Error::Invalid(_) => "invalid",
            Error::Db(_) => "db",
            Error::Io(_) => "io",
            Error::Json(_) => "json",
        }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut out = s.serialize_struct("Error", 2)?;
        out.serialize_field("code", self.code())?;
        out.serialize_field("message", &self.to_string())?;
        out.end()
    }
}
