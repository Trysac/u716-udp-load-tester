//! Integration tests for the public API.

use proptest::prelude::*;
use std::time::Duration;
use udp_load_tester::{Header, HeaderError, Profile, Target, TargetError, Tracker};

fn rate_to_f64(rate: u64) -> f64 {
    f64::from(u32::try_from(rate).unwrap())
}

fn floor_to_u64(value: f64) -> u64 {
    let floored = value.floor();
    format!("{floored:.0}").parse().unwrap()
}

#[test]
fn sends_due_is_a_pure_function_of_elapsed_time() {
    let constant = Profile::constant(1000);
    let first_elapsed = Duration::from_secs(1);
    let second_elapsed = Duration::from_secs(1);
    assert_eq!(
        constant.sends_due(first_elapsed),
        constant.sends_due(second_elapsed)
    );
    assert_eq!(constant.sends_due(Duration::from_secs(2)), 2000);

    let ramp = Profile::ramp(100, 5000, Duration::from_secs(10));
    assert_eq!(
        ramp.sends_due(Duration::from_secs(5)),
        ramp.sends_due(Duration::from_secs(5))
    );

    let burst = Profile::burst(500, Duration::from_secs(1));
    assert_eq!(
        burst.sends_due(Duration::from_secs(2)),
        burst.sends_due(Duration::from_secs(2))
    );

    let steps = Profile::steps(vec![(Duration::from_secs(1), 100)]);
    assert_eq!(
        steps.sends_due(Duration::from_secs(1)),
        steps.sends_due(Duration::from_secs(1))
    );
}

#[test]
fn profile_ramp() {
    let profile = Profile::ramp(100, 5000, Duration::from_secs(10));
    assert_eq!(profile.sends_due(Duration::ZERO), 0);
    assert_eq!(profile.sends_due(Duration::from_secs(10)), 25500);
    assert_eq!(profile.sends_due(Duration::from_secs(20)), 75500);
}

#[test]
fn profile_constant_subsecond_boundaries() {
    let profile = Profile::constant(100);
    assert_eq!(profile.sends_due(Duration::from_millis(290)), 29);
    assert_eq!(profile.sends_due(Duration::from_millis(100)), 10);
}

#[test]
fn profile_burst() {
    let profile = Profile::burst(500, Duration::from_secs(1));
    assert_eq!(profile.sends_due(Duration::from_millis(500)), 0);
    assert_eq!(profile.sends_due(Duration::from_secs(1)), 500);
    assert_eq!(profile.sends_due(Duration::from_secs(2)), 1000);
    let fast = Profile::burst(500, Duration::from_millis(100));
    assert_eq!(fast.sends_due(Duration::from_millis(300)), 1500);
}

#[test]
fn profile_steps() {
    let steps = vec![
        (Duration::from_secs(1), 100),
        (Duration::from_secs(2), 200),
        (Duration::from_secs(3), 300),
    ];
    let profile = Profile::steps(steps);
    assert_eq!(profile.sends_due(Duration::from_millis(500)), 50);
    assert_eq!(profile.sends_due(Duration::from_secs(1)), 100);
    assert_eq!(profile.sends_due(Duration::from_secs(3)), 500);
    assert_eq!(profile.sends_due(Duration::from_secs(4)), 800);
    assert_eq!(profile.sends_due(Duration::from_secs(6)), 1400);
    let fast = Profile::steps(vec![
        (Duration::from_millis(100), 100),
        (Duration::from_millis(100), 200),
    ]);
    assert_eq!(fast.sends_due(Duration::from_millis(190)), 28);
}

#[test]
fn header_roundtrip() {
    let header = Header::new(12345, 42, 987_654_321);
    let bytes = header.encode();
    assert_eq!(&bytes[0..4], b"ULT1");
    let decoded = Header::decode(&bytes).expect("decode");
    assert_eq!(decoded, header);
}

#[test]
fn header_rejects_short() {
    let short = [0_u8; 10];
    assert!(Header::decode(&short).is_err());
}

#[test]
fn header_rejects_bad_magic() {
    let mut bytes = [0_u8; 28];
    bytes[0..4].copy_from_slice(b"BAD!");
    assert!(Header::decode(&bytes).is_err());
}

#[test]
fn tracker_counts_duplicates_reordering_and_late() {
    let mut tracker = Tracker::new(Duration::from_secs(1));
    let t0 = std::time::Instant::now();
    tracker.record_sent(1, t0);
    tracker.record_sent(2, t0 + Duration::from_millis(1));
    tracker.record_sent(3, t0 + Duration::from_millis(2));
    tracker.record_received(3, t0);
    assert_eq!(tracker.received(), 1);
    assert_eq!(tracker.reordered(), 0);
    tracker.record_received(1, t0 + Duration::from_millis(10));
    assert_eq!(tracker.received(), 2);
    assert_eq!(tracker.reordered(), 1);
    tracker.record_received(1, t0 + Duration::from_millis(20));
    assert_eq!(tracker.received(), 3);
    assert_eq!(tracker.duplicated(), 1);
    tracker.record_received(2, t0 + Duration::from_millis(30));
    assert_eq!(tracker.received(), 4);
    assert_eq!(tracker.lost(), 0);
    tracker.record_sent(4, t0 + Duration::from_millis(40));
    tracker.record_sent(5, t0 + Duration::from_millis(41));
    tracker.record_sent(6, t0 + Duration::from_millis(42));
    tracker.record_received(4, t0 + Duration::from_secs(2));
    tracker.record_received(6, t0 + Duration::from_secs(2));
    let t_late = t0 + Duration::from_secs(3);
    tracker.expire_lost(t_late);
    assert_eq!(tracker.lost(), 1);
    tracker.record_received(5, t_late + Duration::from_millis(100));
    assert_eq!(tracker.lost(), 0);
    assert_eq!(tracker.late(), 1);
}

#[test]
fn target_validation() {
    let loopback: std::net::SocketAddr = "127.0.0.1:80".parse().unwrap();
    assert!(Target::new(loopback).is_ok());
    let private: std::net::SocketAddr = "192.168.1.1:80".parse().unwrap();
    assert!(Target::new(private).is_ok());
    let public: std::net::SocketAddr = "8.8.8.8:80".parse().unwrap();
    let error = Target::new(public).unwrap_err();
    assert_eq!(error, TargetError::NotAllowed);
    let mut target = Target::new_authorized(public).unwrap();
    assert_eq!(target.addr(), public);
    assert!(target.is_authorized());
    target.i_am_authorized(false);
    assert!(!target.is_authorized());
    target.i_am_authorized(true);
    assert!(target.is_authorized());
    assert!(target.check_rate(1_000_000).is_ok());
    let error = target.check_rate(1_000_001).unwrap_err();
    match error {
        TargetError::RateTooHigh { rate, max_rate } => {
            assert_eq!(rate, 1_000_001);
            assert_eq!(max_rate, 1_000_000);
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn header_error_messages() {
    let error = Header::decode(&[0_u8; 4]).unwrap_err();
    assert_eq!(error, HeaderError::TooShort);
    assert!(error.to_string().contains("too short"));
    let mut bytes = [0_u8; 28];
    bytes[0..4].copy_from_slice(b"NOPE");
    let error = Header::decode(&bytes).unwrap_err();
    assert_eq!(error, HeaderError::BadMagic);
    assert!(error.to_string().contains("bad magic"));
}

#[test]
fn target_error_messages() {
    assert!(TargetError::NotAllowed.to_string().contains("not allowed"));
    let error = TargetError::RateTooHigh {
        rate: 2_000_000,
        max_rate: 1_000_000,
    };
    assert!(error.to_string().contains("2000000"));
}

#[test]
fn ipv6_target_validation() {
    assert!(Target::new("[::1]:80".parse().unwrap()).is_ok());
    assert!(Target::new("[fd00::1]:80".parse().unwrap()).is_ok());
    assert!(Target::new("[fe80::1]:80".parse().unwrap()).is_ok());
    let public: std::net::SocketAddr = "[2001:db8::1]:80".parse().unwrap();
    assert_eq!(Target::new(public).unwrap_err(), TargetError::NotAllowed);
}

#[test]
fn profile_zero_duration_variants() {
    let ramp = Profile::Ramp {
        start: 0,
        end: 10,
        duration: Duration::ZERO,
    };
    assert_eq!(ramp.sends_due(Duration::from_secs(2)), 20);
    let burst = Profile::Burst {
        count: 5,
        every: Duration::ZERO,
    };
    assert_eq!(burst.sends_due(Duration::from_secs(2)), 0);
    let steps = Profile::steps(Vec::new());
    assert_eq!(steps.sends_due(Duration::from_secs(2)), 0);
}

proptest! {
    #[test]
    fn profile_sends_due_matches_simple_simulation(
        rate in 0u64..1000,
        elapsed_secs in 0.0f64..10.0,
    ) {
        let profile = Profile::constant(rate);
        let elapsed = Duration::from_secs_f64(elapsed_secs);
        let due = profile.sends_due(elapsed);
        let expected = floor_to_u64(elapsed.as_secs_f64() * rate_to_f64(rate));
        prop_assert_eq!(due, expected);
    }
}
