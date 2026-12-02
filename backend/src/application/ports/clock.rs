//! Time source port, so use cases can be tested with a fixed clock.

use time::OffsetDateTime;

pub trait Clock: Send + Sync {
    fn now(&self) -> OffsetDateTime;
}
