//! Tests for `Report` and `RttHistogram`.

use proptest::prelude::*;
use std::time::Duration;
use udp_load_tester::{Report, RttHistogram};

// Report latency percentiles: p50, p90, p99 and max.
#[test]
fn report_json_is_stable() {
    let mut hist = RttHistogram::new();
    hist.add(Duration::from_micros(100));
    hist.add(Duration::from_micros(200));
    hist.add(Duration::from_micros(300));
    let report = Report::new(10, 9, 1, 0, 1, 0, &hist);
    let first_json = report.to_json();
    let second_json = report.to_json();
    assert_eq!(first_json, second_json);
    assert!(first_json.contains("\"schema\":1"));
    assert!(first_json.contains("\"rtt_p50_us\""));
    assert!(first_json.contains("\"rtt_p90_us\""));
    assert!(first_json.contains("\"rtt_p99_us\""));
    assert!(first_json.contains("\"rtt_max_us\""));
    let loss_diff = (report.loss_percent() - 10.0).abs();
    assert!(loss_diff < 1e-9);
}

#[test]
fn histogram_reports_totals_and_handles_extremes() {
    let empty = RttHistogram::default();
    assert_eq!(empty.total(), 0);
    assert_eq!(empty.percentile(0.5), Duration::ZERO);
    let mut hist = RttHistogram::new();
    hist.add(Duration::ZERO);
    hist.add(Duration::from_secs(7200));
    assert_eq!(hist.total(), 2);
    assert_eq!(hist.max(), Duration::from_secs(7200));
    assert!(hist.percentile(0.5) <= Duration::from_secs(3600));
    assert!(hist.percentile(0.99) > Duration::ZERO);
}

#[test]
fn report_handles_zero_sent() {
    let hist = RttHistogram::new();
    let report = Report::new(0, 0, 0, 0, 0, 0, &hist);
    assert!(report.loss_percent() < f64::EPSILON);
    assert!(report.to_json().contains("\"schema\":1"));
}

proptest! {
    #[test]
    fn rtt_histogram_percentile_error_less_than_1_percent(
        values in proptest::collection::vec(1u64..100_000_000, 1..1000)
    ) {
        let mut hist = RttHistogram::new();
        let mut sorted = Vec::new();
        for value in values {
            let rtt = Duration::from_nanos(value);
            hist.add(rtt);
            sorted.push(rtt);
        }
        sorted.sort();
        let total = sorted.len();
        prop_assert!(total > 0);
        let total_f = f64::from(u32::try_from(total).unwrap());
        for (percent, p) in [(50usize, 0.5_f64), (90, 0.9), (99, 0.99)] {
            let approx = hist.percentile(p);
            let ceiled = (p * total_f).ceil();
            let target: usize = format!("{ceiled:.0}").parse().unwrap();
            let exact = sorted[target - 1];
            let approx_ns = approx.as_nanos();
            let exact_ns = exact.as_nanos();
            let diff = approx_ns.abs_diff(exact_ns);
            prop_assert!(
                diff * 100 < exact_ns,
                "percentile {percent}: approx={approx:?}, exact={exact:?}",
            );
        }
    }
}
