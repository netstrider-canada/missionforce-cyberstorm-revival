//! The one error type every module returns. Messages are plain words a player can read in a
//! dialog; the technical detail (an address, a hash) is included where it helps a report.

use std::fmt;

/// Result alias used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// What can go wrong, grouped by what the user can do about it.
#[derive(Debug)]
pub enum Error {
    /// A file or device operation failed; carries the path or device and the OS error.
    Io { what: String, source: std::io::Error },
    /// A file was not in the format we expected (a bad archive, a short header).
    Format(String),
    /// A check failed: a hash or original bytes did not match what the tables say.
    Verify(String),
    /// A known situation we do not handle yet (an unknown edition, a missing drive).
    Unsupported(String),
    /// Revival will not do this, to protect the player's files or PC; the message says why
    /// and what to do instead, and is shown as it is.
    Refused(String),
}

impl Error {
    /// Wrap an I/O error with the thing being read or written.
    pub fn io(what: impl Into<String>, source: std::io::Error) -> Self {
        Error::Io { what: what.into(), source }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { what, source } => write!(f, "{what}: {source}"),
            Error::Format(m) => write!(f, "Unexpected file contents: {m}"),
            Error::Verify(m) => write!(f, "A check failed: {m}"),
            Error::Unsupported(m) => write!(f, "Not supported yet: {m}"),
            Error::Refused(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io { what: "file operation".into(), source: e }
    }
}
