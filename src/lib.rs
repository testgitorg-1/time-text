//! Parse and format [`std::time::Duration`] and [`std::time::SystemTime`] as
//! text that people read and write:
//!
//! - durations in free form, such as `15days 2min 2s` or `1.5h`
//!   ([`parse_duration`], [`format_duration`]);
//! - timestamps in RFC 3339, such as `2018-01-01T12:53:00Z`, always UTC
//!   ([`parse_rfc3339`], [`format_rfc3339`]), plus a lenient variant for human
//!   input such as `2018-01-01 12:53:00` ([`parse_rfc3339_weak`]);
//! - [`Duration`] and [`Timestamp`] newtypes that implement `FromStr` and
//!   `Display`, for command-line arguments and configuration;
//! - with the `serde` feature, the [`serde`](mod@crate::serde) module for
//!   `#[serde(with = "time_text::serde")]`.
//!
//! No dependencies besides the standard library (and `serde`, if enabled).
//!
//! # Compatibility with humantime
//!
//! The API mirrors `humantime` 2.4 and `humantime-serde` 1.1, which are no
//! longer maintained ([RUSTSEC-2026-0542]). Parsing accepts exactly the same
//! inputs and returns the same values and the same errors (variants, offsets
//! and messages); formatting produces the same text. This is checked by
//! differential tests that run both crates on the same inputs.
//!
//! Migration is usually a change of the dependency and the paths:
//!
//! | humantime | time-text |
//! |---|---|
//! | `humantime::parse_duration` etc. | `time_text::parse_duration` etc. |
//! | `humantime::Duration`, `humantime::Timestamp` | `time_text::Duration`, `time_text::Timestamp` |
//! | `humantime::DurationError`, `humantime::TimestampError` | `time_text::DurationError`, `time_text::TimestampError` |
//! | `#[serde(with = "humantime_serde")]` | `#[serde(with = "time_text::serde")]` (feature `serde`) |
//! | `humantime_serde::option`, `humantime_serde::Serde` | `time_text::serde::option`, `time_text::serde::Serde` |
//! | feature `mu` | feature `mu` |
//!
//! Differences, all in cases where humantime panics:
//!
//! - Formatting a `SystemTime` before 1970 works (`1969-12-31T23:59:59Z`);
//!   humantime panics. Parsing still rejects years before 1970, as humantime
//!   does.
//! - `time_text::serde` returns a serializer error for a `SystemTime` that
//!   RFC 3339 cannot express (after the year 9999); humantime-serde panics.
//!
//! # Lenient corners kept for compatibility
//!
//! These are accepted because humantime accepts them, and changing them could
//! break existing configuration files:
//!
//! - Whitespace inside numbers is ignored: `"1 2s"` is 12 seconds.
//! - [`parse_rfc3339_weak`] (and so [`Timestamp::from_str`](std::str::FromStr))
//!   accepts up to five arbitrary bytes after a `Z` (`"2018-02-14T00:28:07Zabc"`),
//!   an empty fraction (`"2018-02-14T00:28:07.Z"`), and does not check the
//!   characters after a `+` that ends a fractional timestamp
//!   (`"2018-02-14T00:28:07.5+99:99"` is read as UTC). Use [`parse_rfc3339`]
//!   for strict input.
//! - A leap second (`:60`) is read as `:59`.
//!
//! [RUSTSEC-2026-0542]: https://rustsec.org/advisories/RUSTSEC-2026-0542.html

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations, unreachable_pub)]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod date;
mod duration;
mod wrapper;

#[cfg(feature = "serde")]
pub mod serde;

pub use self::date::{
    Error as TimestampError, Rfc3339Timestamp, format_rfc3339, format_rfc3339_micros, format_rfc3339_millis,
    format_rfc3339_nanos, format_rfc3339_seconds, parse_rfc3339, parse_rfc3339_weak,
};
pub use self::duration::{Error as DurationError, FormattedDuration, format_duration, parse_duration};
pub use self::wrapper::{Duration, Timestamp};
