//! Parsing and formatting of `std::time::SystemTime` as RFC 3339 timestamps
//! (`2018-02-14T00:28:07Z`), always in UTC.

use std::error::Error as StdError;
use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The largest number of seconds after the Unix epoch that parsing accepts.
///
/// On targets whose `SystemTime` is a 32-bit `time_t` this is the end of
/// 2038, elsewhere the last second of the year 9999 (as in humantime).
#[cfg(all(
    target_pointer_width = "32",
    not(target_os = "windows"),
    not(all(target_arch = "wasm32", not(target_os = "emscripten")))
))]
const MAX_PARSED_SECS: u64 = i32::MAX as u64;
#[cfg(not(all(
    target_pointer_width = "32",
    not(target_os = "windows"),
    not(all(target_arch = "wasm32", not(target_os = "emscripten")))
)))]
const MAX_PARSED_SECS: u64 = 253_402_300_800 - 1;

/// Seconds from 0000-01-01T00:00:00Z to the Unix epoch.
const SECS_YEAR_0_TO_EPOCH: i64 = 62_167_219_200;
/// Seconds from the Unix epoch to 10000-01-01T00:00:00Z.
const SECS_EPOCH_TO_YEAR_10000: i64 = 253_402_300_800;

/// Error returned by [`parse_rfc3339`] and [`parse_rfc3339_weak`].
///
/// Same variants and `Display` texts as `humantime::TimestampError`.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Error {
    /// A numeric component is out of range (for example month 13, or a year
    /// before 1970).
    OutOfRange,
    /// A character where a digit is expected.
    InvalidDigit,
    /// Any other formatting error.
    InvalidFormat,
}

impl StdError for Error {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::OutOfRange => "numeric component is out of range",
            Error::InvalidDigit => "bad character where digit is expected",
            Error::InvalidFormat => "timestamp format is invalid",
        })
    }
}

fn two_digits(hi: u8, lo: u8) -> Result<u64, Error> {
    if hi.is_ascii_digit() && lo.is_ascii_digit() {
        Ok(u64::from(hi - b'0') * 10 + u64::from(lo - b'0'))
    } else {
        Err(Error::InvalidDigit)
    }
}

fn is_leap_year(year: u64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Parses an RFC 3339 timestamp in UTC, such as `2018-02-14T00:28:07Z`.
///
/// - Any number of fractional digits is accepted (`2018-02-14T00:28:07.133Z`);
///   digits after the ninth are ignored.
/// - UTC must be written as `Z` or `+00:00`. Other offsets are rejected.
/// - Years before 1970 are rejected with [`Error::OutOfRange`].
///
/// This accepts exactly the inputs that `humantime::parse_rfc3339` 2.4
/// accepts and returns the same values and errors.
///
/// ```
/// use std::time::{Duration, UNIX_EPOCH};
/// use time_text::parse_rfc3339;
///
/// let t = parse_rfc3339("2018-02-14T00:28:07Z").unwrap();
/// assert_eq!(t, UNIX_EPOCH + Duration::from_secs(1_518_568_087));
/// assert!(parse_rfc3339("2018-02-14 00:28:07").is_err()); // needs T and Z
/// ```
pub fn parse_rfc3339(s: &str) -> Result<SystemTime, Error> {
    let b = s.as_bytes();
    if b.len() < "2018-02-14T00:28:07Z".len() {
        return Err(Error::InvalidFormat);
    }
    if b[10] != b'T' || (b.last() != Some(&b'Z') && !s.ends_with("+00:00")) {
        return Err(Error::InvalidFormat);
    }
    parse_rfc3339_weak(s)
}

/// Parses an RFC 3339-like timestamp meant for human input, such as
/// `2018-02-14 00:28:07`.
///
/// In addition to everything [`parse_rfc3339`] accepts, the separator may be
/// a space instead of `T`, and the `Z`/`+00:00` suffix may be omitted. The
/// time is always taken as UTC.
///
/// This accepts exactly the inputs that `humantime::parse_rfc3339_weak` 2.4
/// accepts and returns the same values and errors. That includes a few
/// lenient corners, kept for compatibility; see the crate documentation.
///
/// ```
/// use std::time::{Duration, UNIX_EPOCH};
/// use time_text::parse_rfc3339_weak;
///
/// let t = parse_rfc3339_weak("2018-02-14 00:28:07").unwrap();
/// assert_eq!(t, UNIX_EPOCH + Duration::from_secs(1_518_568_087));
/// ```
pub fn parse_rfc3339_weak(s: &str) -> Result<SystemTime, Error> {
    let b = s.as_bytes();
    if b.len() < "2018-02-14T00:28:07".len() {
        return Err(Error::InvalidFormat);
    }
    if b[4] != b'-' || b[7] != b'-' || (b[10] != b'T' && b[10] != b' ') || b[13] != b':' || b[16] != b':' {
        return Err(Error::InvalidFormat);
    }
    let year = two_digits(b[0], b[1])? * 100 + two_digits(b[2], b[3])?;
    let month = two_digits(b[5], b[6])?;
    let day = two_digits(b[8], b[9])?;
    let hour = two_digits(b[11], b[12])?;
    let minute = two_digits(b[14], b[15])?;
    let second = two_digits(b[17], b[18])?;

    if year < 1970 || hour > 23 || minute > 59 || second > 60 {
        return Err(Error::OutOfRange);
    }
    // A leap second is read as the second before it.
    let second = second.min(59);

    const DAYS_BEFORE_MONTH: [u64; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    const DAYS_IN_MONTH: [u64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=12).contains(&month) {
        return Err(Error::OutOfRange);
    }
    let leap = is_leap_year(year);
    let month_days = DAYS_IN_MONTH[month as usize - 1] + u64::from(leap && month == 2);
    if day == 0 || day > month_days {
        return Err(Error::OutOfRange);
    }
    let day_of_year = DAYS_BEFORE_MONTH[month as usize - 1] + u64::from(leap && month > 2) + day - 1;
    let prior = year - 1;
    let leap_days = (prior - 1968) / 4 - (prior - 1900) / 100 + (prior - 1600) / 400;
    let days = (year - 1970) * 365 + leap_days + day_of_year;

    let mut nanos = 0u32;
    if b.get(19) == Some(&b'.') {
        let mut scale = 100_000_000u32;
        for (idx, &c) in b.iter().enumerate().skip(20) {
            match c {
                b'Z' if idx == b.len() - 1 => break,
                // The start of "+00:00", which must end the input.
                b'+' if idx + 6 == b.len() => break,
                b'0'..=b'9' => {
                    nanos += scale * u32::from(c - b'0');
                    scale /= 10;
                }
                _ => return Err(Error::InvalidDigit),
            }
        }
    } else if b.len() != 19 && (b.len() > 25 || (b[19] != b'Z' && &b[19..] != b"+00:00")) {
        return Err(Error::InvalidFormat);
    }

    let total = days * 86_400 + hour * 3_600 + minute * 60 + second;
    if total > MAX_PARSED_SECS {
        return Err(Error::OutOfRange);
    }
    Ok(UNIX_EPOCH + Duration::new(total, nanos))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Precision {
    Smart,
    Seconds,
    Millis,
    Micros,
    Nanos,
}

/// A `SystemTime` that implements `Display` as an RFC 3339 timestamp,
/// returned by the `format_rfc3339*` functions.
///
/// Formatting fails with `fmt::Error` (so `to_string()` panics) only for
/// times outside the years 0000 to 9999, which RFC 3339 cannot express.
#[derive(Debug, Clone)]
pub struct Rfc3339Timestamp(SystemTime, Precision);

impl Rfc3339Timestamp {
    /// The time being formatted.
    pub fn get_ref(&self) -> &SystemTime {
        &self.0
    }
}

/// Formats a time as `2018-02-14T00:28:07Z`, with as many fractional digits
/// as needed: none for whole seconds, otherwise all nine.
///
/// The output is always UTC, independent of the system's time zone.
///
/// ```
/// use std::time::{Duration, UNIX_EPOCH};
/// use time_text::format_rfc3339;
///
/// let t = UNIX_EPOCH + Duration::from_secs(1_518_568_087);
/// assert_eq!(format_rfc3339(t).to_string(), "2018-02-14T00:28:07Z");
/// let t = t + Duration::from_millis(5);
/// assert_eq!(format_rfc3339(t).to_string(), "2018-02-14T00:28:07.005000000Z");
/// ```
pub fn format_rfc3339(time: SystemTime) -> Rfc3339Timestamp {
    Rfc3339Timestamp(time, Precision::Smart)
}

/// Formats a time as `2018-02-14T00:28:07Z`, dropping fractional seconds.
pub fn format_rfc3339_seconds(time: SystemTime) -> Rfc3339Timestamp {
    Rfc3339Timestamp(time, Precision::Seconds)
}

/// Formats a time as `2018-02-14T00:28:07.000Z`, always with milliseconds.
pub fn format_rfc3339_millis(time: SystemTime) -> Rfc3339Timestamp {
    Rfc3339Timestamp(time, Precision::Millis)
}

/// Formats a time as `2018-02-14T00:28:07.000000Z`, always with microseconds.
pub fn format_rfc3339_micros(time: SystemTime) -> Rfc3339Timestamp {
    Rfc3339Timestamp(time, Precision::Micros)
}

/// Formats a time as `2018-02-14T00:28:07.000000000Z`, always with
/// nanoseconds.
pub fn format_rfc3339_nanos(time: SystemTime) -> Rfc3339Timestamp {
    Rfc3339Timestamp(time, Precision::Nanos)
}

/// Splits a time into whole seconds relative to the epoch (rounded down)
/// and the nanoseconds within that second.
fn epoch_parts(time: SystemTime) -> Option<(i64, u32)> {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => Some((i64::try_from(after.as_secs()).ok()?, after.subsec_nanos())),
        Err(before) => {
            let before = before.duration();
            let secs = i64::try_from(before.as_secs()).ok()?;
            if before.subsec_nanos() == 0 {
                Some((-secs, 0))
            } else {
                Some((-secs - 1, 1_000_000_000 - before.subsec_nanos()))
            }
        }
    }
}

/// Converts days since 1970-01-01 to (year, month, day), proleptic Gregorian.
/// Valid for any day in the years 0 to 9999 (H. Hinnant's `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153; // March = 0
    let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

impl fmt::Display for Rfc3339Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (secs, nanos) = epoch_parts(self.0).ok_or(fmt::Error)?;
        if !(-SECS_YEAR_0_TO_EPOCH..SECS_EPOCH_TO_YEAR_10000).contains(&secs) {
            return Err(fmt::Error);
        }
        let (year, month, day) = civil_from_days(secs.div_euclid(86_400));
        let of_day = secs.rem_euclid(86_400);
        let (hour, minute, second) = (of_day / 3_600, of_day / 60 % 60, of_day % 60);

        let mut buf = *b"0000-00-00T00:00:00.000000000Z";
        let mut put = |at: usize, width: usize, mut value: u64| {
            for i in (at..at + width).rev() {
                buf[i] = b'0' + (value % 10) as u8;
                value /= 10;
            }
        };
        put(0, 4, year as u64);
        put(5, 2, u64::from(month));
        put(8, 2, u64::from(day));
        put(11, 2, hour as u64);
        put(14, 2, minute as u64);
        put(17, 2, second as u64);
        put(20, 9, u64::from(nanos));

        let fraction_digits = match self.1 {
            Precision::Smart if nanos == 0 => 0,
            Precision::Seconds => 0,
            Precision::Millis => 3,
            Precision::Micros => 6,
            Precision::Smart | Precision::Nanos => 9,
        };
        let text = if fraction_digits == 0 {
            buf[19] = b'Z';
            &buf[..20]
        } else {
            buf[20 + fraction_digits] = b'Z';
            &buf[..21 + fraction_digits]
        };
        // Only ASCII digits and punctuation were written.
        f.write_str(std::str::from_utf8(text).map_err(|_| fmt::Error)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: u64, nanos: u32) -> SystemTime {
        UNIX_EPOCH + Duration::new(secs, nanos)
    }

    #[test]
    fn parse() {
        assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Ok(UNIX_EPOCH));
        assert_eq!(parse_rfc3339("2018-02-14T00:28:07Z"), Ok(at(1_518_568_087, 0)));
        assert_eq!(parse_rfc3339("2018-02-14T00:28:07+00:00"), Ok(at(1_518_568_087, 0)));
        assert_eq!(
            parse_rfc3339("2018-02-14T00:28:07.133Z"),
            Ok(at(1_518_568_087, 133_000_000))
        );
        assert_eq!(
            parse_rfc3339("2018-02-14T00:28:07.1234567891Z"),
            Ok(at(1_518_568_087, 123_456_789))
        );
        assert_eq!(parse_rfc3339("2016-12-31T23:59:60Z"), Ok(at(1_483_228_799, 0)));
        assert_eq!(parse_rfc3339("2000-02-29T00:00:00Z"), Ok(at(951_782_400, 0)));
        assert_eq!(parse_rfc3339_weak("2018-02-14 00:28:07"), Ok(at(1_518_568_087, 0)));
    }

    #[test]
    fn parse_errors() {
        assert_eq!(parse_rfc3339("2018-02-14 00:28:07Z"), Err(Error::InvalidFormat));
        assert_eq!(parse_rfc3339("2018-02-14T00:28:07+01:00"), Err(Error::InvalidFormat));
        assert_eq!(parse_rfc3339("1969-12-31T23:59:59Z"), Err(Error::OutOfRange));
        assert_eq!(parse_rfc3339("2019-02-29T00:00:00Z"), Err(Error::OutOfRange));
        assert_eq!(parse_rfc3339("2018-13-01T00:00:00Z"), Err(Error::OutOfRange));
        assert_eq!(parse_rfc3339("2018-0a-01T00:00:00Z"), Err(Error::InvalidDigit));
        assert_eq!(parse_rfc3339("2018-02-14T00:28:07.1xZ"), Err(Error::InvalidDigit));
        assert_eq!(parse_rfc3339_weak("2018-02-14T00:28"), Err(Error::InvalidFormat));
    }

    #[test]
    fn format() {
        // Nanoseconds are multiples of 100: Windows' SystemTime has 100ns resolution.
        let t = at(1_518_568_087, 123_456_700);
        assert_eq!(format_rfc3339(t).to_string(), "2018-02-14T00:28:07.123456700Z");
        assert_eq!(format_rfc3339_seconds(t).to_string(), "2018-02-14T00:28:07Z");
        assert_eq!(format_rfc3339_millis(t).to_string(), "2018-02-14T00:28:07.123Z");
        assert_eq!(format_rfc3339_micros(t).to_string(), "2018-02-14T00:28:07.123456Z");
        assert_eq!(format_rfc3339_nanos(t).to_string(), "2018-02-14T00:28:07.123456700Z");
        assert_eq!(format_rfc3339(at(0, 0)).to_string(), "1970-01-01T00:00:00Z");
        assert_eq!(
            format_rfc3339(at(253_402_300_799, 0)).to_string(),
            "9999-12-31T23:59:59Z"
        );
        assert_eq!(format_rfc3339(t).get_ref(), &t);
    }

    #[test]
    fn format_before_epoch() {
        // humantime 2.4 panics here.
        let before = |secs: u64, nanos: u32| UNIX_EPOCH.checked_sub(Duration::new(secs, nanos));
        let t = before(1, 0).unwrap();
        assert_eq!(format_rfc3339(t).to_string(), "1969-12-31T23:59:59Z");
        let t = before(0, 100).unwrap();
        assert_eq!(format_rfc3339(t).to_string(), "1969-12-31T23:59:59.999999900Z");
        let t = before(1, 500_000_000).unwrap();
        assert_eq!(format_rfc3339_millis(t).to_string(), "1969-12-31T23:59:58.500Z");
        let t = before(11_644_473_600, 0).unwrap(); // the earliest time on Windows
        assert_eq!(format_rfc3339(t).to_string(), "1601-01-01T00:00:00Z");
        // Not representable on every platform (Windows starts in 1601).
        if let Some(t) = before(SECS_YEAR_0_TO_EPOCH as u64, 0) {
            assert_eq!(format_rfc3339(t).to_string(), "0000-01-01T00:00:00Z");
        }
    }

    #[test]
    fn format_out_of_range_is_an_error() {
        use std::fmt::Write;
        let mut out = String::new();
        let late = UNIX_EPOCH + Duration::from_secs(SECS_EPOCH_TO_YEAR_10000 as u64);
        assert!(write!(out, "{}", format_rfc3339(late)).is_err());
        if let Some(early) = UNIX_EPOCH.checked_sub(Duration::new(SECS_YEAR_0_TO_EPOCH as u64, 0)) {
            if let Some(early) = early.checked_sub(Duration::from_secs(1)) {
                assert!(write!(out, "{}", format_rfc3339(early)).is_err());
            }
        }
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(-719_528), (0, 1, 1));
        assert_eq!(civil_from_days(2_932_896), (9999, 12, 31));
    }
}
