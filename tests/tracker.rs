//! Additional tracker tests.

use proptest::prelude::*;
use std::collections::HashSet;
use std::time::{Duration, Instant};
use udp_load_tester::Tracker;

#[test]
fn tracker_lost_only_after_timeout() {
    let loss_timeout = Duration::from_millis(500);
    let mut tracker = Tracker::new(loss_timeout);
    let t0 = Instant::now();
    tracker.record_sent(1, t0);
    tracker.record_sent(2, t0);
    tracker.record_received(1, t0);
    tracker.record_sent(3, t0 + Duration::from_millis(50));
    tracker.record_received(3, t0 + Duration::from_millis(100));
    tracker.expire_lost(t0 + Duration::from_millis(400));
    assert_eq!(tracker.lost(), 0);
    tracker.expire_lost(t0 + Duration::from_millis(700));
    assert_eq!(tracker.lost(), 1);
}

#[test]
fn tracker_counts_every_sent_datagram_as_lost_when_none_arrive() {
    let loss_timeout = Duration::from_secs(1);
    let mut tracker = Tracker::new(loss_timeout);
    let t0 = Instant::now();
    for seq in 1..=100_u64 {
        tracker.record_sent(seq, t0);
    }
    assert_eq!(tracker.lost(), 0);
    tracker.expire_lost(t0 + loss_timeout);
    assert_eq!(tracker.lost(), 100);
    assert_eq!(tracker.sent(), 100);
    assert_eq!(tracker.received(), 0);
}

#[test]
fn tracker_expires_early_gap_while_stream_advances() {
    let loss_timeout = Duration::from_millis(100);
    let mut tracker = Tracker::new(loss_timeout);
    let t0 = Instant::now();
    for seq in 1..=10_u64 {
        tracker.record_sent(seq, t0);
    }
    for seq in 2..=10_u64 {
        tracker.record_received(
            seq,
            t0 + Duration::from_millis(150) + Duration::from_millis(seq),
        );
    }
    assert_eq!(tracker.lost(), 1);
    assert_eq!(tracker.received(), 9);
}

proptest! {
    #[test]
    fn tracker_counts_match_manual_tracking(
        sequences in proptest::collection::vec(1u64..100, 0..100),
    ) {
        let loss_timeout = Duration::from_secs(10);
        let mut tracker = Tracker::new(loss_timeout);
        let mut received_set = HashSet::new();
        let mut max_seen = 0_u64;
        let mut expected_duplicated = 0_u64;
        let mut expected_reordered = 0_u64;
        let start = Instant::now();
        let max_seq = sequences.iter().copied().max().unwrap_or(0);
        for seq in 1..=max_seq {
            tracker.record_sent(seq, start);
        }
        for (index, seq) in sequences.iter().enumerate() {
            let elapsed_ms = u64::try_from(index).unwrap();
            let now = start + Duration::from_millis(elapsed_ms);
            tracker.record_received(*seq, now);
            if received_set.contains(seq) {
                expected_duplicated += 1;
            } else {
                received_set.insert(*seq);
                if *seq > max_seen {
                    max_seen = *seq;
                } else {
                    expected_reordered += 1;
                }
            }
        }
        tracker.expire_lost(start + Duration::from_secs(100));
        let mut expected_lost = 0_u64;
        for seq in 1..=max_seq {
            if !received_set.contains(&seq) {
                expected_lost += 1;
            }
        }
        prop_assert_eq!(tracker.lost(), expected_lost);
        prop_assert_eq!(tracker.duplicated(), expected_duplicated);
        prop_assert_eq!(tracker.reordered(), expected_reordered);
        prop_assert_eq!(tracker.late(), 0);
    }
}
