//! What goes wrong: why the stage answers no —"the window uses more
//! colours than a palette holds", a missing file, a request that is not
//! JSON—, which stops the conversion with the message.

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

impl From<adeleine::Bad> for Bad {
    fn from(bad: adeleine::Bad) -> Self {
        Bad(bad.message().to_string())
    }
}

impl From<rm2k_render::Bad> for Bad {
    fn from(bad: rm2k_render::Bad) -> Self {
        Bad(bad.message().to_string())
    }
}

pub type Result<T> = std::result::Result<T, Bad>;
