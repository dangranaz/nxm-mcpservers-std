//! Accepted log levels, stored as a small index so they can live in an atomic.

use tracing::Level;

use crate::LogError;

const LEVELS: [(&str, Level); 5] = [
    ("error", Level::ERROR),
    ("warn", Level::WARN),
    ("info", Level::INFO),
    ("debug", Level::DEBUG),
    ("trace", Level::TRACE),
];

/// Index of an accepted level name, or `LogError::InvalidLevel`.
pub(crate) fn index_of(name: &str) -> Result<u8, LogError> {
    LEVELS
        .iter()
        .position(|(level_name, _)| *level_name == name)
        .and_then(|index| u8::try_from(index).ok())
        .ok_or(LogError::InvalidLevel)
}

/// Level name for an index produced by `index_of`.
pub(crate) fn name_of(index: u8) -> &'static str {
    LEVELS
        .get(usize::from(index))
        .map_or("info", |(level_name, _)| level_name)
}

/// `tracing` level for an index produced by `index_of`.
pub(crate) fn level_of(index: u8) -> Level {
    LEVELS
        .get(usize::from(index))
        .map_or(Level::INFO, |(_, level)| *level)
}
