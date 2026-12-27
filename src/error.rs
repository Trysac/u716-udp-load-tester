use std::fmt;

/// Errors related to target validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TargetError {
    /// The target address is not loopback or private and the user has not explicitly authorized it.
    NotAllowed,
    /// The requested rate exceeds the maximum allowed rate.
    RateTooHigh {
        /// The requested rate in packets per second.
        rate: u64,
        /// The maximum allowed rate in packets per second.
        max_rate: u64,
    },
}

impl fmt::Display for TargetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAllowed => write!(
                f,
                "target address is not allowed (must be loopback or private, or explicitly authorized)"
            ),
            Self::RateTooHigh { rate, max_rate } => {
                write!(f, "rate {rate} exceeds maximum allowed rate {max_rate}")
            }
        }
    }
}

impl std::error::Error for TargetError {}

/// Errors related to header encoding/decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderError {
    /// The datagram is too short to contain a valid header.
    TooShort,
    /// The magic bytes in the header do not match.
    BadMagic,
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort => f.write_str("datagram too short for header"),
            Self::BadMagic => f.write_str("bad magic in header"),
        }
    }
}

impl std::error::Error for HeaderError {}
