//! `Duration` and `Timestamp` newtypes that implement `FromStr` and `Display`.

use std::fmt;
use std::ops::Deref;
use std::str::FromStr;
use std::time::{Duration as StdDuration, SystemTime};

use crate::date::{self, format_rfc3339, parse_rfc3339_weak};
use crate::duration::{self, format_duration, parse_duration};

/// A `std::time::Duration` that implements `FromStr` (with
/// [`parse_duration`](crate::parse_duration)) and `Display` (with
/// [`format_duration`](crate::format_duration)).
///
/// Useful wherever `FromStr` is expected, for example as a command-line
/// argument type:
///
/// ```
/// use std::time::Duration;
///
/// let timeout: time_text::Duration = "12h 5min 2ns".parse().unwrap();
/// assert_eq!(*timeout, Duration::new(12 * 3600 + 5 * 60, 2));
/// assert_eq!(timeout.to_string(), "12h 5m 2ns");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Duration(StdDuration);

impl Duration {
    /// Wraps a `std::time::Duration`. Usable in `const` contexts.
    ///
    /// ```
    /// const DEFAULT_TIMEOUT: time_text::Duration =
    ///     time_text::Duration::new(std::time::Duration::from_secs(60));
    /// ```
    pub const fn new(value: StdDuration) -> Self {
        Self(value)
    }
}

impl AsRef<StdDuration> for Duration {
    fn as_ref(&self) -> &StdDuration {
        &self.0
    }
}

impl Deref for Duration {
    type Target = StdDuration;
    fn deref(&self) -> &StdDuration {
        &self.0
    }
}

impl From<Duration> for StdDuration {
    fn from(value: Duration) -> Self {
        value.0
    }
}

impl From<StdDuration> for Duration {
    fn from(value: StdDuration) -> Self {
        Duration(value)
    }
}

impl FromStr for Duration {
    type Err = duration::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_duration(s).map(Duration)
    }
}

impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        format_duration(self.0).fmt(f)
    }
}

/// A `SystemTime` that implements `FromStr` (with the lenient
/// [`parse_rfc3339_weak`](crate::parse_rfc3339_weak), meant for human input)
/// and `Display` (with [`format_rfc3339`](crate::format_rfc3339)).
///
/// ```
/// let t: time_text::Timestamp = "2018-02-16 00:31:37".parse().unwrap();
/// assert_eq!(t.to_string(), "2018-02-16T00:31:37Z");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(SystemTime);

impl AsRef<SystemTime> for Timestamp {
    fn as_ref(&self) -> &SystemTime {
        &self.0
    }
}

impl Deref for Timestamp {
    type Target = SystemTime;
    fn deref(&self) -> &SystemTime {
        &self.0
    }
}

impl From<Timestamp> for SystemTime {
    fn from(value: Timestamp) -> Self {
        value.0
    }
}

impl From<SystemTime> for Timestamp {
    fn from(value: SystemTime) -> Self {
        Timestamp(value)
    }
}

impl FromStr for Timestamp {
    type Err = date::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_rfc3339_weak(s).map(Timestamp)
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        format_rfc3339(self.0).fmt(f)
    }
}
