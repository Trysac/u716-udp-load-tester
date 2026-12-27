//! UDP load testing utility with rate profiles, loss measurement, and echo server.
#![warn(missing_docs)]
#![warn(clippy::all, clippy::pedantic)]
#![forbid(unsafe_code)]

/// Command line interface for the load tester and echo server.
pub mod cli;
mod echo_server;
mod error;
mod header;
mod impairment;
mod jitter;
mod profile;
mod report;
mod target;
mod tracker;
mod util;

pub use echo_server::EchoServer;
pub use error::{HeaderError, TargetError};
pub use header::Header;
pub use impairment::Impairment;
pub use jitter::Jitter;
pub use profile::Profile;
pub use report::{Report, RttHistogram};
pub use target::Target;
pub use tracker::Tracker;
