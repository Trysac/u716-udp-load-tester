use crate::impairment::{Impairment, Rng};
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAX_POLL: Duration = Duration::from_millis(50);

struct PendingReply {
    due: Instant,
    data: Vec<u8>,
    dest: SocketAddr,
}

fn flush_due(socket: &UdpSocket, pending: &mut Vec<PendingReply>, now: Instant) {
    let (due, later): (Vec<_>, Vec<_>) = pending.drain(..).partition(|reply| reply.due <= now);
    for reply in due {
        let _ = socket.send_to(&reply.data, reply.dest);
    }
    *pending = later;
}

/// A UDP echo server that can apply network impairments.
pub struct EchoServer {
    local_addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    dropped: Arc<AtomicU64>,
    handle: JoinHandle<()>,
}

impl EchoServer {
    /// Bind to the given address and start echoing in a background thread.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if binding fails.
    pub fn bind(addr: SocketAddr, impairment: Impairment) -> io::Result<Self> {
        let socket = UdpSocket::bind(addr)?;
        socket.set_read_timeout(Some(MAX_POLL))?;
        let local_addr = socket.local_addr()?;
        let shutdown = Arc::new(AtomicBool::new(false));
        let dropped = Arc::new(AtomicU64::new(0));
        let shutdown_clone = Arc::clone(&shutdown);
        let dropped_clone = Arc::clone(&dropped);
        let handle = thread::spawn(move || {
            let mut rng = Rng::new(impairment.seed);
            let mut buf = vec![0_u8; 65535];
            let mut pending: Vec<PendingReply> = Vec::new();
            while !shutdown_clone.load(Ordering::Relaxed) {
                flush_due(&socket, &mut pending, Instant::now());
                let now = Instant::now();
                let next_due = pending
                    .iter()
                    .map(|reply| reply.due.saturating_duration_since(now))
                    .min()
                    .map_or(MAX_POLL, |delay| delay.min(MAX_POLL));
                let timeout = if next_due.is_zero() {
                    Duration::from_millis(1)
                } else {
                    next_due
                };
                if socket.set_read_timeout(Some(timeout)).is_err() {
                    break;
                }
                match socket.recv_from(&mut buf) {
                    Ok((len, src)) => {
                        let received_at = Instant::now();
                        let r1 = rng.next_f64();
                        if r1 < impairment.drop {
                            dropped_clone.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                        let duplicate = rng.next_f64() < impairment.duplicate;
                        let data = buf[..len].to_vec();
                        let first_due = received_at + impairment.delay;
                        pending.push(PendingReply {
                            due: first_due,
                            data: data.clone(),
                            dest: src,
                        });
                        if duplicate {
                            pending.push(PendingReply {
                                due: first_due + impairment.delay,
                                data,
                                dest: src,
                            });
                        }
                    }
                    Err(e) => {
                        if e.kind() != io::ErrorKind::WouldBlock
                            && e.kind() != io::ErrorKind::TimedOut
                        {
                            break;
                        }
                    }
                }
            }
        });
        Ok(Self {
            local_addr,
            shutdown,
            dropped,
            handle,
        })
    }

    /// Return the local address the server is bound to.
    #[must_use]
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Return the number of datagrams the server has dropped.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Shut down the server, consuming it and waiting for the thread to finish.
    pub fn shutdown(self) {
        self.shutdown.store(true, Ordering::Relaxed);
        let _ = self.handle.join();
    }
}
