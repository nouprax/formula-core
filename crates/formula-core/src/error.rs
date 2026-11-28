use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The input could not be parsed. `offset` is a byte offset into the source.
    Parse { message: String, offset: usize },
    /// [`crate::render_document`]: a `\label` already defined by an earlier
    /// formula (or in `RenderOptions::labels`).
    DuplicateLabel(String),
    /// [`crate::RenderOptions`]: a package not known, or an option a
    /// package does not have or a value it may not take.
    Options(String),
}

impl Error {
    pub(crate) fn parse(message: impl Into<String>, offset: usize) -> Self {
        Error::Parse {
            message: message.into(),
            offset,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Parse { message, offset } => {
                write!(f, "parse error at byte {offset}: {message}")
            }
            Error::DuplicateLabel(label) => write!(f, "label '{label}' multiply defined"),
            Error::Options(message) => write!(f, "render options: {message}"),
        }
    }
}

impl std::error::Error for Error {}
