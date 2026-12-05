//! What goes wrong.
//!
//! A [`Bad`] stops the whole conversion: a text with a letter the font does
//! not have, a request that is not JSON. "This page does not compile" is
//! not one: it is the normal answer for a page, [`Stop::Cannot`], and the
//! page is left out.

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

/// Why a page stopped compiling: it has something the ROM does not know how
/// to do —the normal answer, and the page is left out—, or something that
/// stops the whole conversion.
#[derive(Debug)]
pub enum Stop {
    Cannot,
    Fatal(Bad),
}

impl From<Bad> for Stop {
    fn from(bad: Bad) -> Stop {
        Stop::Fatal(bad)
    }
}

/// What compiling one piece of a page gives.
pub type Step<T> = std::result::Result<T, Stop>;
