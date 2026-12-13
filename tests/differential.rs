//! Differential tests: time-text must behave exactly like humantime 2.4.0 and
//! humantime-serde 1.1.1 (the dev-dependencies) on the same inputs.
//!
//! The number of random cases per test is `TIME_TEXT_DIFF_CASES` (default
//! 100 000). The generator is a fixed-seed xorshift, so runs are reproducible;
//! set `TIME_TEXT_DIFF_SEED` to explore other inputs.

use std::fmt::Write as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct Rng(u64);

impl Rng {
    fn new(stream: u64) -> Rng {
        let seed: u64 = std::env::var("TIME_TEXT_DIFF_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0x5eed);
        Rng((seed ^ stream.wrapping_mul(0x9e37_79b9_7f4a_7c15)) | 1)
    }
    fn next(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u64) as usize]
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

fn cases() -> usize {
    std::env::var("TIME_TEXT_DIFF_CASES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(100_000)
}

const UNITS: &[&str] = &[
    "nanos",
    "nsec",
    "ns",
    "usec",
    "us",
    "µs",
    "millis",
    "msec",
    "ms",
    "seconds",
    "second",
    "secs",
    "sec",
    "s",
    "minutes",
    "minute",
    "min",
    "mins",
    "m",
    "hours",
    "hour",
    "hr",
    "hrs",
    "h",
    "days",
    "day",
    "d",
    "weeks",
    "week",
    "wk",
    "wks",
    "w",
    "months",
    "month",
    "M",
    "years",
    "year",
    "yr",
    "yrs",
    "y",
    // not units
    "",
    "S",
    "H",
    "mo",
    "sex",
    "fortnight",
    "µ",
    "µm",
    "Ms",
    "yearss",
];

const DURATION_CHARS: &[char] = &[
    '0', '1', '2', '5', '7', '9', '0', '1', '3', ' ', ' ', '\t', '\n', '\u{3000}', '\u{a0}', '.', '.', 's', 'm', 'h',
    'd', 'w', 'M', 'y', 'n', 'u', 'µ', 'e', 'c', 'i', 'o', 'r', 'a', 'k', 'l', 't', 'X', '!', '-', '+', ',', 'é', '_',
    '日', '\u{0}',
];

fn number(rng: &mut Rng) -> String {
    match rng.below(16) {
        0 => u64::MAX.to_string(),
        1 => (u64::MAX / 10 + rng.below(3)).to_string(),
        2 => rng.next().to_string(),
        3 => "0".repeat(rng.below(25) as usize + 1),
        4 => (rng.below(1_000_000_000_000) * 1000).to_string(),
        _ => rng.below(1000).to_string(),
    }
}

fn duration_input(rng: &mut Rng) -> String {
    let mut s = String::new();
    if rng.chance(25) {
        for _ in 0..rng.below(14) {
            s.push(rng.pick(DURATION_CHARS));
        }
        return s;
    }
    for i in 0..rng.below(5) + 1 {
        if i > 0 || rng.chance(10) {
            s.push_str(rng.pick::<&str>(&["", " ", "  ", "\t", "\u{3000}", "", ","]));
        }
        s.push_str(&number(rng));
        if rng.chance(30) {
            s.push('.');
            match rng.below(5) {
                0 => {}
                1 => s.push_str(&"0".repeat(rng.below(22) as usize)),
                2 => s.push_str(&rng.next().to_string()),
                _ => s.push_str(&rng.below(1_000_000).to_string()),
            }
        }
        if rng.chance(15) {
            s.push(' ');
        }
        s.push_str(rng.pick(UNITS));
    }
    if rng.chance(10) {
        s.push_str(rng.pick::<&str>(&[" ", "!", " x", "5", "."]));
    }
    s
}

fn duration_value(rng: &mut Rng) -> Duration {
    let secs = match rng.below(6) {
        0 => rng.next(),
        1 => rng.below(60),
        2 => rng.below(86_400 * 400),
        3 => rng.below(31_557_600) * rng.below(1000),
        4 => u64::MAX - rng.below(1000),
        _ => rng.below(1 << 40),
    };
    let nanos = match rng.below(4) {
        0 => 0,
        1 => rng.below(1000) as u32 * 1_000_000,
        _ => rng.below(1_000_000_000) as u32,
    };
    Duration::new(secs, nanos)
}

fn same_duration_result(input: &str) {
    let ours = time_text::parse_duration(input);
    let theirs = humantime::parse_duration(input);
    match (&ours, &theirs) {
        (Ok(a), Ok(b)) => assert_eq!(a, b, "value differs for {input:?}"),
        (Err(a), Err(b)) => {
            assert_eq!(format!("{a:?}"), format!("{b:?}"), "error differs for {input:?}");
            assert_eq!(a.to_string(), b.to_string(), "message differs for {input:?}");
        }
        _ => panic!("results differ for {input:?}: {ours:?} vs {theirs:?}"),
    }
}

#[test]
fn parse_duration_matches_humantime() {
    let mut rng = Rng::new(1);
    let mut accepted = 0;
    for _ in 0..cases() {
        let input = duration_input(&mut rng);
        same_duration_result(&input);
        accepted += usize::from(humantime::parse_duration(&input).is_ok());
    }
    // The generator must produce a meaningful share of valid inputs.
    assert!(accepted * 8 > cases(), "only {accepted} valid inputs");
}

#[test]
fn parse_duration_matches_humantime_on_listed_inputs() {
    let inputs = [
        "",
        " ",
        "0",
        " 0",
        "0 ",
        "00",
        "0s",
        "1",
        "1 ",
        "1.",
        "1.s",
        "1. s",
        "1.5",
        "1.5 ",
        ".5s",
        "1..5s",
        "1.5.5s",
        "1 2s",
        "1s2m",
        "1s 2m",
        "1s  x",
        "1s x",
        "1sx",
        "1s!",
        "1!",
        "x",
        " x",
        "µs",
        "1µs",
        "1µ",
        "1 µs",
        "1.0ns",
        "0.5ns",
        "1.5us",
        "1.0005us",
        "0.1234567891s",
        "0.000000001s",
        "0.0000000001s",
        "1.5h",
        "0.5y",
        "0.3M",
        "18446744073709551615ns",
        "18446744073709551616ns",
        "18446744073709551615s",
        "18446744073709551615ms",
        "584942417355y",
        "584942417356y",
        "1y 18446744073709551615s",
        "2h 37min",
        "15days 2min 2s",
        "1\u{3000}h",
        "1日",
        "1h日",
        "1h 5",
        "1h\t5m",
        "1.00000000000000000000s",
        "1.000000000000000000001s",
    ];
    for input in inputs {
        same_duration_result(input);
    }
}

#[test]
fn format_duration_matches_humantime() {
    let mut rng = Rng::new(2);
    for _ in 0..cases() {
        let value = duration_value(&mut rng);
        let ours = time_text::format_duration(value).to_string();
        let ours = if cfg!(feature = "mu") {
            ours.replace("µs", "us")
        } else {
            ours
        };
        let theirs = humantime::format_duration(value).to_string();
        assert_eq!(ours, theirs, "format differs for {value:?}");
        assert_eq!(
            time_text::parse_duration(&ours),
            Ok(value),
            "no round trip for {value:?}"
        );
    }
}

fn digits(rng: &mut Rng, n: usize) -> String {
    (0..n).map(|_| char::from(b'0' + rng.below(10) as u8)).collect()
}

fn timestamp_input(rng: &mut Rng) -> String {
    let year = match rng.below(6) {
        0 => digits(rng, 4),
        1 => "1969".into(),
        2 => "9999".into(),
        3 => "2000".into(),
        _ => format!("{}", 1970 + rng.below(130)),
    };
    let two = |rng: &mut Rng, max: u64| -> String {
        if rng.chance(10) {
            digits(rng, 2)
        } else {
            format!("{:02}", rng.below(max))
        }
    };
    let month = two(rng, 13);
    let day = two(rng, 32);
    let hour = two(rng, 25);
    let minute = two(rng, 61);
    let second = two(rng, 62);
    let sep = rng.pick::<&str>(&["T", "T", " ", "t", "_"]);
    let mut s = format!("{year}-{month}-{day}{sep}{hour}:{minute}:{second}");
    let frac_len = rng.below(14) as usize;
    let suffix = match rng.below(14) {
        0 => String::new(),
        1 | 2 => "Z".into(),
        3 => "+00:00".into(),
        4 => format!(".{}Z", digits(rng, frac_len)),
        5 => format!(".{}+00:00", digits(rng, frac_len % 12 + 1)),
        6 => format!(".{}", digits(rng, frac_len % 12)),
        7 => (rng.pick::<&str>(&[
            "Zabc", "Z ", "ZZ", "+01:00", "-00:00", "z", "+00:0", "+00:000", "Zabcdef",
        ]))
        .into(),
        8 => (rng.pick::<&str>(&[".Z", ".+00:00", ".1+99:99", ".1Z1", ".1x", ".1+00:00Z", ".+", ". "])).into(),
        _ => "Z".into(),
    };
    s.push_str(&suffix);
    if rng.chance(25) {
        // Mutate one position with an arbitrary char (possibly multi-byte).
        let chars: Vec<char> = s.chars().collect();
        let at = rng.below(chars.len() as u64 + 1) as usize;
        let c = rng.pick(&['0', '9', 'T', 'Z', ' ', '-', ':', '.', '+', 'é', '日', 'a', '\u{0}']);
        let mut out: String = chars[..at.min(chars.len())].iter().collect();
        out.push(c);
        if rng.chance(50) && at < chars.len() {
            out.extend(&chars[at + 1..]);
        } else {
            out.extend(&chars[at.min(chars.len())..]);
        }
        s = out;
    }
    if rng.chance(5) {
        let keep = rng.below(s.len() as u64) as usize;
        while !s.is_char_boundary(keep) && !s.is_empty() {
            s.pop();
        }
        if s.is_char_boundary(keep) {
            s.truncate(keep);
        }
    }
    s
}

fn same_timestamp_results(input: &str) {
    let pairs = [
        (
            time_text::parse_rfc3339(input),
            humantime::parse_rfc3339(input),
            "strict",
        ),
        (
            time_text::parse_rfc3339_weak(input),
            humantime::parse_rfc3339_weak(input),
            "weak",
        ),
    ];
    for (ours, theirs, kind) in pairs {
        match (&ours, &theirs) {
            (Ok(a), Ok(b)) => assert_eq!(a, b, "{kind} value differs for {input:?}"),
            (Err(a), Err(b)) => {
                assert_eq!(format!("{a:?}"), format!("{b:?}"), "{kind} error differs for {input:?}");
                assert_eq!(a.to_string(), b.to_string());
            }
            _ => panic!("{kind} results differ for {input:?}: {ours:?} vs {theirs:?}"),
        }
    }
}

#[test]
fn parse_rfc3339_matches_humantime() {
    let mut rng = Rng::new(3);
    let (mut strict_ok, mut weak_ok) = (0, 0);
    for _ in 0..cases() {
        let input = timestamp_input(&mut rng);
        same_timestamp_results(&input);
        strict_ok += usize::from(humantime::parse_rfc3339(&input).is_ok());
        weak_ok += usize::from(humantime::parse_rfc3339_weak(&input).is_ok());
    }
    assert!(
        strict_ok * 10 > cases() && weak_ok * 8 > cases(),
        "{strict_ok} / {weak_ok} valid inputs"
    );
}

#[test]
fn parse_rfc3339_matches_humantime_on_listed_inputs() {
    let inputs = [
        "",
        "2018-02-14T00:28:07",
        "2018-02-14T00:28:07Z",
        "2018-02-14 00:28:07",
        "2018-02-14T00:28:07+00:00",
        "2018-02-14T00:28:07.Z",
        "2018-02-14T00:28:07.",
        "2018-02-14T00:28:07Zabcde",
        "2018-02-14T00:28:07Zabcdef",
        "2018-02-14T00:28:07.5+99:99",
        "2018-02-14T00:28:07.5+",
        "2018-02-14T00:28:07.5Z+00:00",
        "1970-01-01T00:00:00Z",
        "1969-12-31T23:59:59Z",
        "9999-12-31T23:59:59Z",
        "9999-12-31T23:59:60Z",
        "2016-12-31T23:59:60Z",
        "2000-02-29T00:00:00Z",
        "1900-02-29T00:00:00Z",
        "2100-02-29T00:00:00Z",
        "2018-02-14T24:00:00Z",
        "2018-02-14T23:60:00Z",
        "2018-00-14T00:00:00Z",
        "2018-02-00T00:00:00Z",
        "2018-02-14T00:28:07.123456789123456789Z",
        "2018-02-14é00:28:07Z",
        "2018-02-14T00:28:07é",
        "2018-02-14T00:28:0éZ",
        "\u{0}018-02-14T00:28:07Z",
    ];
    for input in inputs {
        same_timestamp_results(input);
    }
}

fn time_value(rng: &mut Rng) -> SystemTime {
    let secs = match rng.below(5) {
        0 => rng.below(253_402_300_800),
        1 => 253_402_300_800 - 1 - rng.below(100_000),
        2 => rng.below(100_000),
        3 => 951_782_400 + rng.below(86_400 * 3) - 86_400, // around 2000-02-29
        _ => rng.below(4_102_444_800),                     // until 2100
    };
    let nanos = match rng.below(4) {
        0 => 0,
        1 => rng.below(1000) as u32 * 1_000_000,
        2 => rng.below(1_000_000) as u32 * 1000,
        _ => rng.below(1_000_000_000) as u32,
    };
    UNIX_EPOCH + Duration::new(secs, nanos)
}

#[test]
fn format_rfc3339_matches_humantime() {
    let mut rng = Rng::new(4);
    for _ in 0..cases() {
        let t = time_value(&mut rng);
        assert_eq!(
            time_text::format_rfc3339(t).to_string(),
            humantime::format_rfc3339(t).to_string()
        );
        assert_eq!(
            time_text::format_rfc3339_seconds(t).to_string(),
            humantime::format_rfc3339_seconds(t).to_string()
        );
        assert_eq!(
            time_text::format_rfc3339_millis(t).to_string(),
            humantime::format_rfc3339_millis(t).to_string()
        );
        assert_eq!(
            time_text::format_rfc3339_micros(t).to_string(),
            humantime::format_rfc3339_micros(t).to_string()
        );
        let nanos = time_text::format_rfc3339_nanos(t).to_string();
        assert_eq!(nanos, humantime::format_rfc3339_nanos(t).to_string());
        assert_eq!(time_text::parse_rfc3339(&nanos), Ok(t), "no round trip for {nanos}");
    }
}

#[test]
fn format_rfc3339_fails_like_humantime_after_year_9999() {
    let t = UNIX_EPOCH + Duration::from_secs(253_402_300_800);
    let (mut ours, mut theirs) = (String::new(), String::new());
    assert!(write!(ours, "{}", time_text::format_rfc3339(t)).is_err());
    assert!(write!(theirs, "{}", humantime::format_rfc3339(t)).is_err());
}

#[test]
fn wrappers_match_humantime() {
    let mut rng = Rng::new(5);
    for _ in 0..cases() / 10 {
        let input = duration_input(&mut rng);
        let ours = input.parse::<time_text::Duration>().map(|d| (*d, d.to_string()));
        let theirs = input.parse::<humantime::Duration>().map(|d| (*d, d.to_string()));
        match (ours, theirs) {
            (Ok((a, sa)), Ok((b, sb))) => {
                assert_eq!(a, b);
                if !cfg!(feature = "mu") {
                    assert_eq!(sa, sb);
                }
            }
            (Err(a), Err(b)) => assert_eq!(format!("{a:?}"), format!("{b:?}")),
            (a, b) => panic!("results differ for {input:?}: {a:?} vs {b:?}"),
        }
        let input = timestamp_input(&mut rng);
        let ours = input.parse::<time_text::Timestamp>().map(|t| (*t, t.to_string()));
        let theirs = input.parse::<humantime::Timestamp>().map(|t| (*t, t.to_string()));
        match (ours, theirs) {
            (Ok(a), Ok(b)) => assert_eq!(a, b),
            (Err(a), Err(b)) => assert_eq!(format!("{a:?}"), format!("{b:?}")),
            (a, b) => panic!("results differ for {input:?}: {a:?} vs {b:?}"),
        }
    }
}

#[cfg(feature = "serde")]
mod serde_compat {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct Ours {
        #[serde(with = "time_text::serde")]
        timeout: Duration,
        #[serde(with = "time_text::serde")]
        at: SystemTime,
        #[serde(default, with = "time_text::serde::option")]
        retry: Option<Duration>,
        #[serde(default, with = "time_text::serde")]
        until: Option<SystemTime>,
    }

    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct Theirs {
        #[serde(with = "humantime_serde")]
        timeout: Duration,
        #[serde(with = "humantime_serde")]
        at: SystemTime,
        #[serde(default, with = "humantime_serde::option")]
        retry: Option<Duration>,
        #[serde(default, with = "humantime_serde")]
        until: Option<SystemTime>,
    }

    #[test]
    fn serialization_matches_humantime_serde() {
        let mut rng = Rng::new(6);
        for _ in 0..cases() / 10 {
            let (timeout, at) = (duration_value(&mut rng), time_value(&mut rng));
            let retry = rng.chance(50).then(|| duration_value(&mut rng));
            let until = rng.chance(50).then(|| time_value(&mut rng));
            let ours = serde_json::to_string(&Ours {
                timeout,
                at,
                retry,
                until,
            })
            .unwrap();
            let theirs = serde_json::to_string(&Theirs {
                timeout,
                at,
                retry,
                until,
            })
            .unwrap();
            if !cfg!(feature = "mu") {
                assert_eq!(ours, theirs);
            }
            let back: Ours = serde_json::from_str(&ours).unwrap();
            assert_eq!(
                back,
                Ours {
                    timeout,
                    at,
                    retry,
                    until
                }
            );
            let toml_text = toml::to_string(&Ours {
                timeout,
                at,
                retry,
                until,
            })
            .unwrap();
            assert_eq!(
                toml::from_str::<Ours>(&toml_text).unwrap(),
                Ours {
                    timeout,
                    at,
                    retry,
                    until
                }
            );
        }
    }

    #[test]
    fn deserialization_matches_humantime_serde() {
        let mut rng = Rng::new(7);
        for _ in 0..cases() / 10 {
            let timeout = duration_input(&mut rng);
            let at = timestamp_input(&mut rng);
            let retry = if rng.chance(30) {
                "null".to_string()
            } else {
                serde_json::to_string(&duration_input(&mut rng)).unwrap()
            };
            let json = format!(
                r#"{{"timeout":{},"at":{},"retry":{}}}"#,
                serde_json::to_string(&timeout).unwrap(),
                serde_json::to_string(&at).unwrap(),
                retry
            );
            let ours = serde_json::from_str::<Ours>(&json);
            let theirs = serde_json::from_str::<Theirs>(&json);
            match (ours, theirs) {
                (Ok(a), Ok(b)) => {
                    assert_eq!((a.timeout, a.at, a.retry, a.until), (b.timeout, b.at, b.retry, b.until));
                }
                (Err(a), Err(b)) => assert_eq!(a.to_string(), b.to_string(), "for {json}"),
                (a, b) => panic!("results differ for {json}: {a:?} vs {b:?}"),
            }
        }
    }

    #[test]
    fn non_string_input_is_rejected_like_humantime_serde() {
        for json in [
            r#"{"timeout":5,"at":"2018-02-14T00:28:07Z"}"#,
            r#"{"timeout":"5s","at":null}"#,
        ] {
            let ours = serde_json::from_str::<Ours>(json).unwrap_err().to_string();
            let theirs = serde_json::from_str::<Theirs>(json).unwrap_err().to_string();
            assert_eq!(ours, theirs);
        }
    }

    #[test]
    fn unrepresentable_time_is_an_error_not_a_panic() {
        let at = UNIX_EPOCH + Duration::from_secs(253_402_300_800);
        let value = Ours {
            timeout: Duration::ZERO,
            at,
            retry: None,
            until: None,
        };
        let err = serde_json::to_string(&value).unwrap_err().to_string();
        assert!(err.contains("RFC 3339"), "{err}");
    }
}
