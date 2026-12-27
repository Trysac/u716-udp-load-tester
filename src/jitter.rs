//! RFC 3550 interarrival jitter estimation.

/// Interarrival jitter estimator following RFC 3550.
///
/// The estimator updates its value with `J += (|D| - J) / 16`, where `D` is
/// the difference between successive transit times.
#[derive(Debug, Clone, Copy, Default)]
pub struct Jitter {
    value: f64,
}

impl Jitter {
    /// Create a new estimator with zero jitter.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Update the estimator with a transit-time difference `d`.
    pub fn update(&mut self, d: f64) {
        self.value += (d.abs() - self.value) / 16.0;
    }

    /// Return the current jitter estimate.
    #[must_use]
    pub fn value(&self) -> f64 {
        self.value
    }
}
