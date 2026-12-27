use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Tracks sent and received datagrams, computing loss, duplicates, reordering, and late arrivals.
#[derive(Debug, Clone)]
pub struct Tracker {
    loss_timeout: Duration,
    sent: u64,
    received: u64,
    duplicated: u64,
    reordered: u64,
    late: u64,
    lost: u64,
    max_seen: u64,
    sent_seq: HashMap<u64, Instant>,
    lost_seq: HashSet<u64>,
    received_seq: HashSet<u64>,
}

impl Tracker {
    /// Create a new tracker with a given loss timeout.
    #[must_use]
    pub fn new(loss_timeout: Duration) -> Self {
        Self {
            loss_timeout,
            sent: 0,
            received: 0,
            duplicated: 0,
            reordered: 0,
            late: 0,
            lost: 0,
            max_seen: 0,
            sent_seq: HashMap::new(),
            lost_seq: HashSet::new(),
            received_seq: HashSet::new(),
        }
    }

    /// Record that a datagram with the given sequence was sent at time `now`.
    pub fn record_sent(&mut self, seq: u64, now: Instant) {
        self.sent += 1;
        if !self.received_seq.contains(&seq) && !self.lost_seq.contains(&seq) {
            self.sent_seq.entry(seq).or_insert(now);
        }
    }

    /// Record that a datagram with the given sequence was received at time `now`.
    pub fn record_received(&mut self, seq: u64, now: Instant) {
        self.received += 1;
        if self.received_seq.contains(&seq) {
            self.duplicated += 1;
            self.expire_lost_up_to(now, self.max_seen);
            return;
        }
        self.received_seq.insert(seq);
        self.sent_seq.remove(&seq);
        if seq > self.max_seen {
            self.max_seen = seq;
        } else {
            self.reordered += 1;
        }
        if self.lost_seq.remove(&seq) {
            self.late += 1;
            self.lost = self.lost.saturating_sub(1);
        }
        let limit = self.max_seen;
        self.expire_lost_up_to(now, limit);
    }

    fn expire_lost_up_to(&mut self, now: Instant, limit: u64) {
        let expired: Vec<u64> = self
            .sent_seq
            .iter()
            .filter(|&(&seq, &sent_at)| {
                seq <= limit && now.saturating_duration_since(sent_at) >= self.loss_timeout
            })
            .map(|(&seq, _)| seq)
            .collect();
        for seq in expired {
            self.sent_seq.remove(&seq);
            if !self.received_seq.contains(&seq) && self.lost_seq.insert(seq) {
                self.lost += 1;
            }
        }
    }

    /// Mark missing sequences as lost if they have been missing longer than `loss_timeout`.
    pub fn expire_lost(&mut self, now: Instant) {
        let expired: Vec<u64> = self
            .sent_seq
            .iter()
            .filter(|&(_, &sent_at)| now.saturating_duration_since(sent_at) >= self.loss_timeout)
            .map(|(&seq, _)| seq)
            .collect();
        for seq in expired {
            self.sent_seq.remove(&seq);
            if !self.received_seq.contains(&seq) && self.lost_seq.insert(seq) {
                self.lost += 1;
            }
        }
    }

    /// Number of datagrams sent.
    #[must_use]
    pub fn sent(&self) -> u64 {
        self.sent
    }

    /// Number of datagrams received (including duplicates).
    #[must_use]
    pub fn received(&self) -> u64 {
        self.received
    }

    /// Number of duplicate datagrams received.
    #[must_use]
    pub fn duplicated(&self) -> u64 {
        self.duplicated
    }

    /// Number of datagrams received out of order.
    #[must_use]
    pub fn reordered(&self) -> u64 {
        self.reordered
    }

    /// Number of datagrams that arrived after being declared lost.
    #[must_use]
    pub fn late(&self) -> u64 {
        self.late
    }

    /// Number of datagrams considered lost (after loss timeout).
    #[must_use]
    pub fn lost(&self) -> u64 {
        self.lost
    }
}
