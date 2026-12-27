use crate::util::{floor_to_u64, u64_to_f64};
use std::time::Duration;

const NANOS_PER_SEC: u128 = 1_000_000_000;

fn clamp_u64(value: u128) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

/// A rate profile that determines how many datagrams should be sent over time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Profile {
    /// Constant packet rate.
    Constant {
        /// Packet rate in datagrams per second.
        rate: u64,
    },
    /// Linear ramp from `start` to `end` over `duration`.
    Ramp {
        /// Starting rate in datagrams per second.
        start: u64,
        /// Ending rate in datagrams per second.
        end: u64,
        /// Duration of the ramp.
        duration: Duration,
    },
    /// Burst of `count` datagrams instantly every `every` interval.
    Burst {
        /// Number of datagrams in each burst.
        count: u64,
        /// Interval between bursts.
        every: Duration,
    },
    /// Sequence of steps, each with a duration and constant rate.
    Steps {
        /// `(duration, rate)` pairs describing each step.
        steps: Vec<(Duration, u64)>,
    },
}

impl Profile {
    /// Create a constant rate profile.
    #[must_use]
    pub fn constant(rate: u64) -> Self {
        Self::Constant { rate }
    }

    /// Create a linear ramp profile.
    ///
    /// # Panics
    ///
    /// Panics if `duration` is zero.
    #[must_use]
    pub fn ramp(start: u64, end: u64, duration: Duration) -> Self {
        assert!(duration > Duration::ZERO, "ramp duration must be positive");
        Self::Ramp {
            start,
            end,
            duration,
        }
    }

    /// Create a burst profile.
    ///
    /// # Panics
    ///
    /// Panics if `every` is zero.
    #[must_use]
    pub fn burst(count: u64, every: Duration) -> Self {
        assert!(every > Duration::ZERO, "burst interval must be positive");
        Self::Burst { count, every }
    }

    /// Create a steps profile from a vector of `(duration, rate)` pairs.
    #[must_use]
    pub fn steps(steps: Vec<(Duration, u64)>) -> Self {
        Self::Steps { steps }
    }

    /// Return the total number of datagrams that should have been sent by the given elapsed time.
    ///
    /// This is a pure function, deterministic given the profile and elapsed time.
    #[must_use]
    pub fn sends_due(&self, elapsed: Duration) -> u64 {
        let elapsed_ns = elapsed.as_nanos();
        match self {
            Self::Constant { rate } => {
                clamp_u64(elapsed_ns.saturating_mul(u128::from(*rate)) / NANOS_PER_SEC)
            }
            Self::Ramp {
                start,
                end,
                duration,
            } => {
                let t = elapsed.as_secs_f64();
                if duration.is_zero() {
                    return floor_to_u64(u64_to_f64(*end) * t);
                }
                let dur = duration.as_secs_f64();
                let start_rate = u64_to_f64(*start);
                let end_rate = u64_to_f64(*end);
                if elapsed <= *duration {
                    floor_to_u64(start_rate * t + (end_rate - start_rate) * t * t / (2.0 * dur))
                } else {
                    let total_at_dur = start_rate * dur + (end_rate - start_rate) * dur / 2.0;
                    floor_to_u64(total_at_dur + end_rate * (t - dur))
                }
            }
            Self::Burst { count, every } => {
                let every_ns = every.as_nanos();
                if every_ns == 0 {
                    return 0;
                }
                clamp_u64((elapsed_ns / every_ns).saturating_mul(u128::from(*count)))
            }
            Self::Steps { steps } => {
                let mut remaining = elapsed_ns;
                let mut total: u128 = 0;
                for (step_duration, rate) in steps {
                    let step_ns = step_duration.as_nanos();
                    if step_ns == 0 {
                        continue;
                    }
                    if remaining >= step_ns {
                        total = total.saturating_add(step_ns.saturating_mul(u128::from(*rate)));
                        remaining -= step_ns;
                    } else {
                        total = total.saturating_add(remaining.saturating_mul(u128::from(*rate)));
                        break;
                    }
                }
                clamp_u64(total / NANOS_PER_SEC)
            }
        }
    }
}
