//! How a message's level looks and reads.

use crate::types::Tone;

/// How serious a message is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LogLevel {
    /// Something happened.
    #[default]
    Info,
    /// Something went well.
    Good,
    /// Something needs watching.
    Warn,
    /// Something failed.
    Error,
}

impl LogLevel {
    pub(crate) fn tone(self) -> Tone {
        match self {
            Self::Info => Tone::Blue,
            Self::Good => Tone::Green,
            Self::Warn => Tone::Pink,
            Self::Error => Tone::Red,
        }
    }

    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Info => "INF",
            Self::Good => "OK",
            Self::Warn => "WRN",
            Self::Error => "ERR",
        }
    }
}
