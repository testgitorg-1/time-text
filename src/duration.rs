//! Parsing and formatting of `std::time::Duration` values such as `1h 30min`.

use std::error::Error as StdError;
use std::fmt;
use std::time::Duration;

const SECS_PER_MINUTE: u64 = 60;
const SECS_PER_HOUR: u64 = 3600;
const SECS_PER_DAY: u64 = 86_400;
const SECS_PER_WEEK: u64 = 7 * SECS_PER_DAY;
/// A month is 30.44 days, as in humantime.
const SECS_PER_MONTH: u64 = 2_630_016;
/// A year is 365.25 days, as in humantime.
const SECS_PER_YEAR: u64 = 31_557_600;
const NANOS_PER_SEC: u64 = 1_000_000_000;

/// Error returned by [`parse_duration`].
///
/// The variants, their fields and their `Display` texts are the same as those
/// of `humantime::DurationError`, so code that matches on them keeps working.
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Error {
    /// A character that is neither a digit, a letter, `µ`, `.` nor whitespace.
    ///
    /// The field is the byte offset of the character in the input. (Directly
    /// after a `.`, the offset of the `.` is reported, as humantime does.)
    InvalidCharacter(usize),
    /// A number was expected, for example in `2 hours min`.
    ///
    /// The field is a byte offset into the input.
    NumberExpected(usize),
    /// The unit is not one of the supported units, or it is missing (`unit`
    /// is empty then, as in `"10"`).
    UnknownUnit {
        /// Byte offset where the unit starts.
        start: usize,
        /// Byte offset where the unit ends (exclusive).
        end: usize,
        /// The unit as written.
        unit: String,
        /// The number in front of the unit (its integer part).
        value: u64,
    },
    /// The value is too large, or it needs a precision below one nanosecond
    /// (such as `0.5ns`).
    NumberOverflow,
    /// The input is empty or consists only of whitespace.
    Empty,
}

impl StdError for Error {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidCharacter(offset) => write!(f, "invalid character at {}", offset),
            Error::NumberExpected(offset) => write!(f, "expected number at {}", offset),
            Error::UnknownUnit { unit, value, .. } if unit.is_empty() => {
                write!(f, "time unit needed, for example {0}sec or {0}ms", value)
            }
            Error::UnknownUnit { unit, .. } => write!(
                f,
                "unknown time unit {:?}, supported units: ns, us/µs, ms, sec, min, hours, days, \
                 weeks, months, years (and few variations)",
                unit
            ),
            Error::NumberOverflow => f.write_str(
                "number is too large or cannot be represented without a lack of precision \
                 (values below 1ns are not supported)",
            ),
            Error::Empty => f.write_str("value was empty"),
        }
    }
}

#[derive(Clone, Copy)]
enum Unit {
    Nanosecond,
    Microsecond,
    Millisecond,
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

impl Unit {
    fn from_name(name: &str) -> Option<Unit> {
        Some(match name {
            "nanos" | "nsec" | "ns" => Unit::Nanosecond,
            "usec" | "us" | "µs" => Unit::Microsecond,
            "millis" | "msec" | "ms" => Unit::Millisecond,
            "seconds" | "second" | "secs" | "sec" | "s" => Unit::Second,
            "minutes" | "minute" | "min" | "mins" | "m" => Unit::Minute,
            "hours" | "hour" | "hr" | "hrs" | "h" => Unit::Hour,
            "days" | "day" | "d" => Unit::Day,
            "weeks" | "week" | "wk" | "wks" | "w" => Unit::Week,
            "months" | "month" | "M" => Unit::Month,
            "years" | "year" | "yr" | "yrs" | "y" => Unit::Year,
            _ => return None,
        })
    }

    /// The value `n` of this unit as (seconds, nanoseconds).
    fn whole(self, n: u64) -> Result<(u64, u64), Error> {
        Ok(match self {
            Unit::Nanosecond => (0, n),
            Unit::Microsecond => (0, mul(n, 1_000)?),
            Unit::Millisecond => (0, mul(n, 1_000_000)?),
            Unit::Second => (n, 0),
            Unit::Minute => (mul(n, SECS_PER_MINUTE)?, 0),
            Unit::Hour => (mul(n, SECS_PER_HOUR)?, 0),
            Unit::Day => (mul(n, SECS_PER_DAY)?, 0),
            Unit::Week => (mul(n, SECS_PER_WEEK)?, 0),
            Unit::Month => (mul(n, SECS_PER_MONTH)?, 0),
            Unit::Year => (mul(n, SECS_PER_YEAR)?, 0),
        })
    }

    /// The fraction `num / den` of this unit as (seconds, nanoseconds).
    ///
    /// The result must be exact: for units of an hour and longer it must be a
    /// whole number of seconds, for shorter units a whole number of
    /// nanoseconds. Otherwise the value is rejected with `NumberOverflow`.
    fn fraction(self, num: u64, den: u64) -> Result<(u64, u64), Error> {
        Ok(match self {
            Unit::Nanosecond => return Err(Error::NumberOverflow),
            Unit::Microsecond => (0, exact_div(mul(num, 1_000)?, den)?),
            Unit::Millisecond => (0, exact_div(mul(num, 1_000_000)?, den)?),
            Unit::Second => (0, exact_div(mul(num, NANOS_PER_SEC)?, den)?),
            Unit::Minute => (0, exact_div(mul(num, 60 * NANOS_PER_SEC)?, den)?),
            Unit::Hour => (exact_div(mul(num, SECS_PER_HOUR)?, den)?, 0),
            Unit::Day => (exact_div(mul(num, SECS_PER_DAY)?, den)?, 0),
            Unit::Week => (exact_div(mul(num, SECS_PER_WEEK)?, den)?, 0),
            Unit::Month => (exact_div(mul(num, SECS_PER_MONTH)?, den)?, 0),
            Unit::Year => (exact_div(mul(num, SECS_PER_YEAR)?, den)?, 0),
        })
    }
}

fn mul(a: u64, b: u64) -> Result<u64, Error> {
    a.checked_mul(b).ok_or(Error::NumberOverflow)
}

fn exact_div(a: u64, b: u64) -> Result<u64, Error> {
    if a % b == 0 {
        Ok(a / b)
    } else {
        Err(Error::NumberOverflow)
    }
}

fn is_unit_char(c: char) -> bool {
    c.is_ascii_alphabetic() || c == 'µ'
}

fn digit(c: char) -> u64 {
    u64::from(c as u32 - '0' as u32)
}

/// A digit sequence after a `.`, as `numerator / denominator`.
#[derive(Clone, Copy)]
struct Fraction {
    numerator: u64,
    denominator: u64,
}

/// Single-pass parser over the input. Offsets are byte offsets.
struct Parser<'a> {
    src: &'a str,
    pos: usize,
    total: Duration,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    /// Skips whitespace and reads the first digit of the next number.
    ///
    /// `Ok(None)` at the end of the input. A non-digit is reported with the
    /// offset where skipping started.
    fn first_digit(&mut self) -> Result<Option<u64>, Error> {
        let start = self.pos;
        while let Some(c) = self.bump() {
            match c {
                '0'..='9' => return Ok(Some(digit(c))),
                c if c.is_whitespace() => {}
                _ => return Err(Error::NumberExpected(start)),
            }
        }
        Ok(None)
    }

    fn run(mut self) -> Result<Duration, Error> {
        let mut value = self.first_digit()?.ok_or(Error::Empty)?;
        loop {
            // The rest of the number. Whitespace inside it is skipped.
            let mut fraction = None;
            let mut mark = self.pos;
            while let Some(c) = self.bump() {
                match c {
                    '0'..='9' => {
                        value = value
                            .checked_mul(10)
                            .and_then(|v| v.checked_add(digit(c)))
                            .ok_or(Error::NumberOverflow)?;
                    }
                    c if c.is_whitespace() => {}
                    c if is_unit_char(c) => break,
                    '.' => {
                        fraction = Some(self.fraction(&mut mark)?);
                        break;
                    }
                    _ => return Err(Error::InvalidCharacter(mark)),
                }
                mark = self.pos;
            }

            // The unit: letters up to whitespace, a digit or the end.
            let unit_start = mark;
            let mut unit_end = self.pos;
            let mut next_value = None;
            while let Some(c) = self.bump() {
                match c {
                    '0'..='9' => {
                        next_value = Some(digit(c));
                        break;
                    }
                    c if c.is_whitespace() => break,
                    c if is_unit_char(c) => {}
                    _ => return Err(Error::InvalidCharacter(unit_end)),
                }
                unit_end = self.pos;
            }
            self.add(value, fraction, unit_start, unit_end)?;

            value = match next_value {
                Some(v) => v,
                None => match self.first_digit()? {
                    Some(v) => v,
                    None => return Ok(self.total),
                },
            };
        }
    }

    /// Reads the digits after a `.`. `mark` tracks the offset that errors
    /// report, and ends at the first unit character.
    fn fraction(&mut self, mark: &mut usize) -> Result<Fraction, Error> {
        let mut numerator = 0u64;
        let mut denominator = 1u64;
        while let Some(c) = self.bump() {
            match c {
                '0'..='9' => {
                    denominator = mul(denominator, 10)?;
                    numerator = numerator
                        .checked_mul(10)
                        .and_then(|v| v.checked_add(digit(c)))
                        .ok_or(Error::NumberOverflow)?;
                }
                c if c.is_whitespace() => {}
                c if is_unit_char(c) => break,
                _ => return Err(Error::InvalidCharacter(*mark)),
            }
            *mark = self.pos;
        }
        if denominator == 1 {
            // No digit after the `.`, as in `1.` or `1.s`.
            return Err(Error::InvalidCharacter(*mark));
        }
        Ok(Fraction { numerator, denominator })
    }

    fn add(&mut self, value: u64, fraction: Option<Fraction>, start: usize, end: usize) -> Result<(), Error> {
        let name = &self.src[start..end];
        let unit = Unit::from_name(name).ok_or_else(|| Error::UnknownUnit {
            start,
            end,
            unit: name.to_owned(),
            value,
        })?;
        let (secs, nanos) = unit.whole(value)?;
        self.add_parts(secs, nanos)?;
        if let Some(Fraction { numerator, denominator }) = fraction {
            let (secs, nanos) = unit.fraction(numerator, denominator)?;
            self.add_parts(secs, nanos)?;
        }
        Ok(())
    }

    fn add_parts(&mut self, secs: u64, nanos: u64) -> Result<(), Error> {
        let nanos = nanos
            .checked_add(u64::from(self.total.subsec_nanos()))
            .ok_or(Error::NumberOverflow)?;
        let secs = secs
            .checked_add(nanos / NANOS_PER_SEC)
            .and_then(|s| s.checked_add(self.total.as_secs()))
            .ok_or(Error::NumberOverflow)?;
        self.total = Duration::new(secs, (nanos % NANOS_PER_SEC) as u32);
        Ok(())
    }
}

/// Parses a duration such as `1hour 12min 5s`.
///
/// The input is a sequence of numbers, each followed by a unit. Whitespace
/// between the parts is optional. Numbers may have a fractional part
/// (`1.5h`, `0.25s`) as long as the result is a whole number of nanoseconds.
/// The single exception to "every number needs a unit" is `"0"`.
///
/// Units (case-sensitive):
///
/// | Unit | Spellings |
/// |---|---|
/// | nanoseconds | `nanos`, `nsec`, `ns` |
/// | microseconds | `usec`, `us`, `µs` |
/// | milliseconds | `millis`, `msec`, `ms` |
/// | seconds | `seconds`, `second`, `secs`, `sec`, `s` |
/// | minutes | `minutes`, `minute`, `mins`, `min`, `m` |
/// | hours | `hours`, `hour`, `hrs`, `hr`, `h` |
/// | days | `days`, `day`, `d` |
/// | weeks | `weeks`, `week`, `wks`, `wk`, `w` |
/// | months (30.44 days) | `months`, `month`, `M` |
/// | years (365.25 days) | `years`, `year`, `yrs`, `yr`, `y` |
///
/// This accepts exactly the inputs that `humantime::parse_duration` 2.4
/// accepts and returns the same values and errors.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use time_text::parse_duration;
///
/// assert_eq!(parse_duration("2h 37min"), Ok(Duration::new(9420, 0)));
/// assert_eq!(parse_duration("32ms"), Ok(Duration::new(0, 32_000_000)));
/// assert_eq!(parse_duration("1.5s"), Ok(Duration::new(1, 500_000_000)));
/// assert!(parse_duration("10").is_err()); // unit missing
/// ```
pub fn parse_duration(s: &str) -> Result<Duration, Error> {
    if s == "0" {
        return Ok(Duration::ZERO);
    }
    Parser {
        src: s,
        pos: 0,
        total: Duration::ZERO,
    }
    .run()
}

/// Formats a duration like `2h 37m` or `1year 2months 3days 4h 5m 6s 7ms`.
///
/// The output can be parsed back with [`parse_duration`] to the same value.
/// It is the same text that `humantime::format_duration` 2.4 produces.
///
/// ```
/// use std::time::Duration;
/// use time_text::format_duration;
///
/// assert_eq!(format_duration(Duration::new(9420, 0)).to_string(), "2h 37m");
/// assert_eq!(format_duration(Duration::new(0, 32_000_000)).to_string(), "32ms");
/// assert_eq!(format_duration(Duration::ZERO).to_string(), "0s");
/// ```
pub fn format_duration(value: Duration) -> FormattedDuration {
    FormattedDuration(value)
}

/// A duration that implements `Display`, returned by [`format_duration`].
#[derive(Debug, Clone)]
pub struct FormattedDuration(Duration);

impl FormattedDuration {
    /// The duration being formatted.
    pub fn get_ref(&self) -> &Duration {
        &self.0
    }
}

struct Items<'a, 'b> {
    f: &'a mut fmt::Formatter<'b>,
    started: bool,
}

impl Items<'_, '_> {
    fn item(&mut self, value: u64, name: &str, plural: bool) -> fmt::Result {
        if value == 0 {
            return Ok(());
        }
        if self.started {
            self.f.write_str(" ")?;
        }
        self.started = true;
        write!(self.f, "{}{}", value, name)?;
        if plural && value > 1 {
            self.f.write_str("s")?;
        }
        Ok(())
    }
}

impl fmt::Display for FormattedDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let secs = self.0.as_secs();
        let nanos = u64::from(self.0.subsec_nanos());
        if secs == 0 && nanos == 0 {
            return f.write_str("0s");
        }
        let in_year = secs % SECS_PER_YEAR;
        let in_month = in_year % SECS_PER_MONTH;
        let in_day = in_month % SECS_PER_DAY;

        let mut items = Items { f, started: false };
        items.item(secs / SECS_PER_YEAR, "year", true)?;
        items.item(in_year / SECS_PER_MONTH, "month", true)?;
        items.item(in_month / SECS_PER_DAY, "day", true)?;
        items.item(in_day / SECS_PER_HOUR, "h", false)?;
        items.item(in_day % SECS_PER_HOUR / SECS_PER_MINUTE, "m", false)?;
        items.item(in_day % SECS_PER_MINUTE, "s", false)?;
        items.item(nanos / 1_000_000, "ms", false)?;
        let micro = if cfg!(feature = "mu") { "µs" } else { "us" };
        items.item(nanos / 1_000 % 1_000, micro, false)?;
        items.item(nanos % 1_000, "ns", false)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(secs: u64, nanos: u32) -> Result<Duration, Error> {
        Ok(Duration::new(secs, nanos))
    }

    #[test]
    fn units() {
        assert_eq!(parse_duration("17nsec"), d(0, 17));
        assert_eq!(parse_duration("17nanos"), d(0, 17));
        assert_eq!(parse_duration("78us"), d(0, 78_000));
        assert_eq!(parse_duration("163µs"), d(0, 163_000));
        assert_eq!(parse_duration("31millis"), d(0, 31_000_000));
        assert_eq!(parse_duration("1second"), d(1, 0));
        assert_eq!(parse_duration("12mins"), d(720, 0));
        assert_eq!(parse_duration("7hrs"), d(25_200, 0));
        assert_eq!(parse_duration("2days"), d(172_800, 0));
        assert_eq!(parse_duration("104wks"), d(2 * 31_449_600, 0));
        assert_eq!(parse_duration("12M"), d(31_560_192, 0));
        assert_eq!(parse_duration("1y"), d(31_557_600, 0));
        assert_eq!(parse_duration("7yrs"), d(7 * 31_557_600, 0));
    }

    #[test]
    fn combinations() {
        assert_eq!(parse_duration("15days 2min 2s"), d(15 * 86_400 + 122, 0));
        assert_eq!(parse_duration("1h30m"), d(5_400, 0));
        assert_eq!(parse_duration("  1 h  "), d(3_600, 0));
        assert_eq!(parse_duration("1 2s"), d(12, 0));
        assert_eq!(parse_duration("0"), d(0, 0));
        assert_eq!(parse_duration("0s"), d(0, 0));
    }

    #[test]
    fn fractions() {
        assert_eq!(parse_duration("1.5h"), d(5_400, 0));
        assert_eq!(parse_duration("0.25s"), d(0, 250_000_000));
        assert_eq!(parse_duration("1.000001ms"), d(0, 1_000_001));
        assert_eq!(parse_duration("0.5ns"), Err(Error::NumberOverflow));
        assert_eq!(parse_duration("0.0000000001s"), Err(Error::NumberOverflow));
        assert_eq!(parse_duration("1."), Err(Error::InvalidCharacter(1)));
        assert_eq!(parse_duration("1.s"), Err(Error::InvalidCharacter(1)));
    }

    #[test]
    fn errors() {
        assert_eq!(parse_duration(""), Err(Error::Empty));
        assert_eq!(parse_duration("   "), Err(Error::Empty));
        assert_eq!(parse_duration("x"), Err(Error::NumberExpected(0)));
        assert_eq!(parse_duration("1s x"), Err(Error::NumberExpected(3)));
        assert_eq!(parse_duration("1s!"), Err(Error::InvalidCharacter(2)));
        assert_eq!(parse_duration("1!"), Err(Error::InvalidCharacter(1)));
        assert_eq!(
            parse_duration("10"),
            Err(Error::UnknownUnit {
                start: 2,
                end: 2,
                unit: String::new(),
                value: 10
            })
        );
        assert_eq!(
            parse_duration("3 fortnights"),
            Err(Error::UnknownUnit {
                start: 2,
                end: 12,
                unit: "fortnights".into(),
                value: 3
            })
        );
        assert_eq!(parse_duration("18446744073709551616s"), Err(Error::NumberOverflow));
        assert_eq!(parse_duration("584942417356y"), Err(Error::NumberOverflow));
    }

    #[test]
    fn error_messages() {
        let unit_missing = parse_duration("10").unwrap_err().to_string();
        assert_eq!(unit_missing, "time unit needed, for example 10sec or 10ms");
        assert_eq!(Error::Empty.to_string(), "value was empty");
    }

    #[test]
    fn format() {
        let f = |s, n| format_duration(Duration::new(s, n)).to_string();
        assert_eq!(f(0, 0), "0s");
        assert_eq!(f(9_420, 0), "2h 37m");
        assert_eq!(f(0, 32_000_000), "32ms");
        assert_eq!(f(31_557_600, 0), "1year");
        let micro = if cfg!(feature = "mu") { "µs" } else { "us" };
        let all = f(2 * 31_557_600 + 2_630_016 + 86_400 + 1, 1_001_001);
        assert_eq!(all, format!("2years 1month 1day 1s 1ms 1{micro} 1ns"));
        assert_eq!(format_duration(Duration::new(5, 0)).get_ref(), &Duration::new(5, 0));
    }

    #[test]
    fn format_round_trips() {
        for &(s, n) in &[
            (0, 1),
            (59, 999_999_999),
            (86_399, 0),
            (u64::MAX, 999_999_999),
            (123_456_789, 42),
        ] {
            let value = Duration::new(s, n);
            assert_eq!(parse_duration(&format_duration(value).to_string()), Ok(value));
        }
    }
}
