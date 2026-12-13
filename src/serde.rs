//! Serde support for `Duration` and `SystemTime` fields, as text.
//! Requires the `serde` feature.
//!
//! This module replaces the `humantime-serde` crate and has the same API:
//! use it with `#[serde(with = "time_text::serde")]` for `Duration`,
//! `SystemTime` and their `Option`s, or wrap values in [`Serde`].
//!
//! - Durations are written with [`format_duration`](crate::format_duration)
//!   and read with [`parse_duration`](crate::parse_duration).
//! - Times are written with [`format_rfc3339`](crate::format_rfc3339) and read
//!   with [`parse_rfc3339_weak`](crate::parse_rfc3339_weak).
//!
//! ```
//! # #[cfg(feature = "serde")] {
//! use std::time::{Duration, SystemTime};
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(Serialize, Deserialize)]
//! struct Config {
//!     #[serde(with = "time_text::serde")]
//!     timeout: Duration,
//!     #[serde(default, with = "time_text::serde::option")]
//!     retry_after: Option<Duration>,
//!     #[serde(with = "time_text::serde")]
//!     not_before: SystemTime,
//! }
//! # }
//! ```
//!
//! One difference to humantime-serde: serializing a `SystemTime` that RFC 3339
//! cannot express (after the year 9999 or before the year 0) returns a
//! serializer error instead of panicking.

use std::fmt;
use std::fmt::Write as _;
use std::ops::{Deref, DerefMut};
use std::time::{Duration, SystemTime};

use ::serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};

/// Deserializes a `Duration`, `SystemTime` or an `Option` of either from a
/// string. For `#[serde(with = "time_text::serde")]`.
pub fn deserialize<'de, T, D>(d: D) -> Result<T, D::Error>
where
    Serde<T>: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Serde::deserialize(d).map(Serde::into_inner)
}

/// Serializes a `Duration`, `SystemTime` or an `Option` of either as a
/// string. For `#[serde(with = "time_text::serde")]`.
pub fn serialize<T, S>(value: &T, s: S) -> Result<S::Ok, S::Error>
where
    for<'a> Serde<&'a T>: Serialize,
    S: Serializer,
{
    Serde::from(value).serialize(s)
}

/// A wrapper that (de)serializes the wrapped `Duration`, `SystemTime` or
/// `Option` of either as text.
///
/// ```
/// # #[cfg(feature = "serde")] {
/// use std::time::Duration;
/// use time_text::serde::Serde;
///
/// let parsed: Serde<Duration> = serde_json::from_str("\"1h 30m\"").unwrap();
/// assert_eq!(*parsed, Duration::from_secs(5400));
/// # }
/// ```
#[derive(Copy, Clone, Eq, Hash, PartialEq, Default)]
pub struct Serde<T>(T);

impl<T: fmt::Debug> fmt::Debug for Serde<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<T> Deref for Serde<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for Serde<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T> Serde<T> {
    /// Returns the wrapped value.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> From<T> for Serde<T> {
    fn from(value: T) -> Serde<T> {
        Serde(value)
    }
}

impl<'de> Deserialize<'de> for Serde<Duration> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl de::Visitor<'_> for Visitor {
            type Value = Duration;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a duration")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Duration, E> {
                crate::parse_duration(v).map_err(|_| E::invalid_value(de::Unexpected::Str(v), &self))
            }
        }
        d.deserialize_str(Visitor).map(Serde)
    }
}

impl<'de> Deserialize<'de> for Serde<SystemTime> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl de::Visitor<'_> for Visitor {
            type Value = SystemTime;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a timestamp")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<SystemTime, E> {
                crate::parse_rfc3339_weak(v).map_err(|_| E::invalid_value(de::Unexpected::Str(v), &self))
            }
        }
        d.deserialize_str(Visitor).map(Serde)
    }
}

impl<'de> Deserialize<'de> for Serde<Option<Duration>> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Serde(Option::<Serde<Duration>>::deserialize(d)?.map(Serde::into_inner)))
    }
}

impl<'de> Deserialize<'de> for Serde<Option<SystemTime>> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Serde(
            Option::<Serde<SystemTime>>::deserialize(d)?.map(Serde::into_inner),
        ))
    }
}

impl Serialize for Serde<&Duration> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&crate::format_duration(*self.0).to_string())
    }
}

impl Serialize for Serde<Duration> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Serde(&self.0).serialize(s)
    }
}

impl Serialize for Serde<&SystemTime> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut text = String::with_capacity(30);
        write!(text, "{}", crate::format_rfc3339(*self.0)).map_err(|_| {
            ser::Error::custom("time cannot be written as RFC 3339 (it is outside the years 0000 to 9999)")
        })?;
        s.serialize_str(&text)
    }
}

impl Serialize for Serde<SystemTime> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Serde(&self.0).serialize(s)
    }
}

impl Serialize for Serde<&Option<Duration>> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Some(value) => s.serialize_some(&Serde(value)),
            None => s.serialize_none(),
        }
    }
}

impl Serialize for Serde<Option<Duration>> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Serde(&self.0).serialize(s)
    }
}

impl Serialize for Serde<&Option<SystemTime>> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Some(value) => s.serialize_some(&Serde(value)),
            None => s.serialize_none(),
        }
    }
}

impl Serialize for Serde<Option<SystemTime>> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Serde(&self.0).serialize(s)
    }
}

/// For `Option<Duration>` and `Option<SystemTime>` fields:
/// `#[serde(default, with = "time_text::serde::option")]`.
///
/// `None` is written as the format's null value; a missing field needs
/// `#[serde(default)]`.
pub mod option {
    use super::Serde;
    use ::serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// Serializes an `Option<Duration>` or `Option<SystemTime>`.
    pub fn serialize<T, S>(value: &Option<T>, s: S) -> Result<S::Ok, S::Error>
    where
        for<'a> Serde<&'a T>: Serialize,
        S: Serializer,
    {
        match value {
            Some(v) => s.serialize_some(&Serde(v)),
            None => s.serialize_none(),
        }
    }

    /// Deserializes an `Option<Duration>` or `Option<SystemTime>`.
    pub fn deserialize<'de, T, D>(d: D) -> Result<Option<T>, D::Error>
    where
        Serde<T>: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        Ok(Option::<Serde<T>>::deserialize(d)?.map(Serde::into_inner))
    }
}
