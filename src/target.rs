use crate::error::TargetError;
use std::net::{IpAddr, SocketAddr};

/// Maximum allowed send rate in packets per second.
pub const MAX_RATE: u64 = 1_000_000;

/// Represents a target address with authorization status.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    addr: SocketAddr,
    authorized: bool,
}

impl Target {
    /// Create a new target, validating that the address is loopback or private.
    ///
    /// # Errors
    ///
    /// Returns [`TargetError::NotAllowed`] if the address is not loopback or private.
    pub fn new(addr: SocketAddr) -> Result<Self, TargetError> {
        if !Self::is_allowed_addr(addr.ip()) {
            return Err(TargetError::NotAllowed);
        }
        Ok(Self {
            addr,
            authorized: false,
        })
    }

    /// Create a new target with explicit authorization, allowing any address.
    ///
    /// # Errors
    ///
    /// This function cannot fail, but is kept for API symmetry.
    pub fn new_authorized(addr: SocketAddr) -> Result<Self, TargetError> {
        Ok(Self {
            addr,
            authorized: true,
        })
    }

    /// Set the authorization flag.
    pub fn i_am_authorized(&mut self, authorized: bool) {
        self.authorized = authorized;
    }

    /// Return whether the target has been explicitly authorized.
    #[must_use]
    pub fn is_authorized(&self) -> bool {
        self.authorized
    }

    /// Return the target address.
    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Check if the given rate is allowed.
    ///
    /// # Errors
    ///
    /// Returns [`TargetError::RateTooHigh`] if the rate exceeds [`MAX_RATE`].
    pub fn check_rate(&self, rate: u64) -> Result<(), TargetError> {
        if rate > MAX_RATE {
            return Err(TargetError::RateTooHigh {
                rate,
                max_rate: MAX_RATE,
            });
        }
        Ok(())
    }

    fn is_allowed_addr(ip: IpAddr) -> bool {
        match ip {
            IpAddr::V4(v4) => v4.is_loopback() || v4.is_private(),
            IpAddr::V6(v6) => {
                v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local()
            }
        }
    }
}
