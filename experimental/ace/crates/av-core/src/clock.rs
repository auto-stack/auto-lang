//! Monotonic clock abstraction for native and `wasm32-unknown-unknown`.
//!
//! On native targets, [`MonotonicInstant`] is a zero-cost type alias for
//! [`std::time::Instant`]. On `wasm32-unknown-unknown` (which lacks
//! `std::time::Instant::now()`), it provides a non-panicking monotonic stub
//! while AV step/frame/slot budgets and the browser Worker hard timeout enforce
//! bounded execution.

#[cfg(not(target_arch = "wasm32"))]
pub type MonotonicInstant = std::time::Instant;

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonotonicInstant;

#[cfg(target_arch = "wasm32")]
impl MonotonicInstant {
    #[inline]
    pub fn now() -> Self {
        Self
    }

    #[inline]
    pub fn elapsed(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }
}

#[cfg(target_arch = "wasm32")]
impl std::ops::Add<std::time::Duration> for MonotonicInstant {
    type Output = Self;

    #[inline]
    fn add(self, _rhs: std::time::Duration) -> Self::Output {
        Self
    }
}
