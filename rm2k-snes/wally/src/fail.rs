//! What goes wrong: why the stage answers no —"the map's colours cannot
//! be split", a missing file, a request that is not JSON—, which stops the
//! conversion with the message.

use std::fmt;

/// Why the stage said no.
#[derive(Clone, Debug)]
pub struct Bad {
    message: String,
    /// The map is sound and the console has no room for it: the cartridge
    /// goes without that map, and not without the rest. Anything else —a
    /// missing file, a wrong request, a promise of our own broken— stops
    /// the conversion.
    pub does_not_fit: bool,
    /// What was tried before saying so, and how each went wrong, by its name
    /// in [`crate::report`]: only of one that does not fit.
    pub tried: Vec<(String, String)>,
}

impl Bad {
    pub fn new<S: Into<String>>(message: S) -> Self {
        Bad {
            message: message.into(),
            does_not_fit: false,
            tried: Vec::new(),
        }
    }

    /// The map does not fit the console.
    pub fn does_not_fit<S: Into<String>>(message: S) -> Self {
        Bad {
            does_not_fit: true,
            ..Bad::new(message)
        }
    }

    /// The same, saying it tried `strategy` too and why it was not enough.
    pub fn having_tried<S: Into<String>, W: Into<String>>(mut self, strategy: S, why: W) -> Self {
        self.tried.push((strategy.into(), why.into()));
        self
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for Bad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Bad {}

/// The background's every no is that the map does not fit: see
/// `background/fail.rs`.
impl From<crate::background::Bad> for Bad {
    fn from(bad: crate::background::Bad) -> Self {
        Bad::does_not_fit(bad.0)
    }
}

impl From<rm2k_render::Bad> for Bad {
    fn from(bad: rm2k_render::Bad) -> Self {
        Bad::new(bad.message())
    }
}

pub type Result<T> = std::result::Result<T, Bad>;
