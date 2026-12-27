//! Tests for the RFC 3550 jitter estimator.

use udp_load_tester::Jitter;

#[test]
fn jitter_known_values() {
    // J += (|D| - J) / 16
    let mut jitter = Jitter::new();
    assert!(jitter.value().abs() < f64::EPSILON);
    jitter.update(16.0);
    assert!((jitter.value() - 1.0).abs() < 1e-12);
    jitter.update(-16.0);
    assert!((jitter.value() - 1.9375).abs() < 1e-12);
    jitter.update(0.0);
    assert!((jitter.value() - 1.816_406_25).abs() < 1e-12);
}
