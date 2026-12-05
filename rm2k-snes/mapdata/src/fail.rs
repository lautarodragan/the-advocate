//! What goes wrong: why the stage answers no —"a map's background does
//! not fit in its stream", a missing file, a request that is not JSON—,
//! which stops the conversion with the message.

use std::fmt;

/// Why the stage said no, as the message the conversion stops with.
#[derive(Debug)]
pub struct Bad(pub String);

impl Bad {
    pub fn new<S: Into<String>>(message: S) -> Self {
        Bad(message.into())
    }

    pub fn message(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Bad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Bad {}

pub type Result<T> = std::result::Result<T, Bad>;
