//! The one error type: the music does not fit, a song does not encode, a
//! call that makes no sense. Each stops the conversion with its message.

use std::fmt;

/// Why the stage said no, as the message the conversion stops with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bad(pub String);

impl Bad {
    pub fn new<S: Into<String>>(message: S) -> Self {
        Bad(message.into())
    }
}

impl fmt::Display for Bad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Bad {}

impl From<rm2k_project::Error> for Bad {
    fn from(e: rm2k_project::Error) -> Bad {
        Bad(e.0)
    }
}

impl From<gunter::fail::Bad> for Bad {
    fn from(e: gunter::fail::Bad) -> Bad {
        Bad(e.0)
    }
}

pub type Result<T> = std::result::Result<T, Bad>;
