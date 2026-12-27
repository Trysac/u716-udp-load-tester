use crate::util::{ceil_to_u64, floor_to_u64, u64_to_f64, u128_to_f64};
use std::time::Duration;

/// A histogram for round-trip times with relative error < 1%.
#[derive(Debug, Clone)]
pub struct RttHistogram {
    base: f64,
    min: Duration,
    upper: Duration,
    buckets: Vec<u64>,
    total: u64,
    max_value: Duration,
}

impl RttHistogram {
    /// Create a new histogram.
    #[must_use]
    pub fn new() -> Self {
        let min = Duration::from_nanos(1);
        let upper = Duration::from_secs(3600);
        let base: f64 = 1.005;
        let min_ns = u128_to_f64(min.as_nanos());
        let max_ns = u128_to_f64(upper.as_nanos());
        let count = ceil_to_u64((max_ns.ln() - min_ns.ln()) / base.ln());
        let num_buckets = usize::try_from(count).unwrap_or(usize::MAX).max(1);
        Self {
            base,
            min,
            upper,
            buckets: vec![0; num_buckets],
            total: 0,
            max_value: Duration::ZERO,
        }
    }

    /// Add a round-trip time sample.
    pub fn add(&mut self, rtt: Duration) {
        let index = if rtt < self.min {
            0
        } else if rtt >= self.upper {
            self.buckets.len() - 1
        } else {
            let value_ns = u128_to_f64(rtt.as_nanos());
            let min_ns = u128_to_f64(self.min.as_nanos());
            let raw = ((value_ns.ln() - min_ns.ln()) / self.base.ln()).floor();
            let idx = floor_to_u64(raw);
            usize::try_from(idx)
                .unwrap_or(usize::MAX)
                .min(self.buckets.len() - 1)
        };
        self.buckets[index] += 1;
        self.total += 1;
        if rtt > self.max_value {
            self.max_value = rtt;
        }
    }

    /// Estimate the percentile (0..1) as a duration.
    #[must_use]
    pub fn percentile(&self, p: f64) -> Duration {
        if self.total == 0 {
            return Duration::ZERO;
        }
        let target = ceil_to_u64(p * u64_to_f64(self.total)).max(1);
        let mut cumulative = 0_u64;
        let mut result = self.max_value;
        for (i, count) in self.buckets.iter().enumerate() {
            let before = cumulative;
            cumulative += *count;
            if cumulative >= target {
                let exponent = i32::try_from(i).unwrap_or(i32::MAX);
                let lower = u128_to_f64(self.min.as_nanos()) * self.base.powi(exponent);
                let upper = lower * self.base;
                let fraction = (u64_to_f64(target) - u64_to_f64(before)) / u64_to_f64(*count);
                let value = lower + fraction * (upper - lower);
                result = Duration::from_nanos(floor_to_u64(value));
                break;
            }
        }
        result
    }

    /// Get the maximum observed value.
    #[must_use]
    pub fn max(&self) -> Duration {
        self.max_value
    }

    /// Total number of samples.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.total
    }
}

impl Default for RttHistogram {
    fn default() -> Self {
        Self::new()
    }
}

/// A report of load test results.
#[derive(Debug, Clone)]
pub struct Report {
    schema: u8,
    sent: u64,
    received: u64,
    lost: u64,
    duplicated: u64,
    reordered: u64,
    late: u64,
    loss_percent: f64,
    rtt_p50_us: u64,
    rtt_p90_us: u64,
    rtt_p99_us: u64,
    rtt_max_us: u64,
}

impl Report {
    /// Create a report from tracker counts and an RTT histogram.
    #[must_use]
    pub fn new(
        sent: u64,
        received: u64,
        lost: u64,
        duplicated: u64,
        reordered: u64,
        late: u64,
        rtt_hist: &RttHistogram,
    ) -> Self {
        let loss_percent = if sent > 0 {
            u64_to_f64(lost) / u64_to_f64(sent) * 100.0
        } else {
            0.0
        };
        Self {
            schema: 1,
            sent,
            received,
            lost,
            duplicated,
            reordered,
            late,
            loss_percent,
            rtt_p50_us: u64::try_from(rtt_hist.percentile(0.5).as_micros()).unwrap_or(u64::MAX),
            rtt_p90_us: u64::try_from(rtt_hist.percentile(0.9).as_micros()).unwrap_or(u64::MAX),
            rtt_p99_us: u64::try_from(rtt_hist.percentile(0.99).as_micros()).unwrap_or(u64::MAX),
            rtt_max_us: u64::try_from(rtt_hist.max().as_micros()).unwrap_or(u64::MAX),
        }
    }

    /// Return the loss percentage.
    #[must_use]
    pub fn loss_percent(&self) -> f64 {
        self.loss_percent
    }

    /// Serialize the report to a JSON string.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::json!({
            "schema": self.schema,
            "sent": self.sent,
            "received": self.received,
            "lost": self.lost,
            "duplicated": self.duplicated,
            "reordered": self.reordered,
            "late": self.late,
            "loss_percent": self.loss_percent,
            "rtt_p50_us": self.rtt_p50_us,
            "rtt_p90_us": self.rtt_p90_us,
            "rtt_p99_us": self.rtt_p99_us,
            "rtt_max_us": self.rtt_max_us,
        })
        .to_string()
    }
}
