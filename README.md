# time-text

Parse and format `std::time::Duration` and `std::time::SystemTime` as text:

```rust
use std::time::Duration;

assert_eq!(time_text::parse_duration("1h 30min")?, Duration::from_secs(5400));
assert_eq!(time_text::format_duration(Duration::from_secs(5400)).to_string(), "1h 30m");

let t = time_text::parse_rfc3339("2018-02-14T00:28:07Z")?;
assert_eq!(time_text::format_rfc3339(t).to_string(), "2018-02-14T00:28:07Z");
```

- Durations in free form: `15days 2min 2s`, `1.5h`, `250ms`, `2 weeks`.
- Timestamps in RFC 3339, always UTC, plus a lenient form for human input
  (`2018-02-14 00:28:07`).
- `Duration` and `Timestamp` newtypes with `FromStr`/`Display`, for
  command-line arguments (clap etc.) and configuration.
- Optional `serde` feature: `#[serde(with = "time_text::serde")]`.
- No dependencies besides `std` (and `serde` when enabled). No `unsafe`.
  MSRV: Rust 1.85.

## Why this crate: a maintained, compatible successor to humantime

[`humantime`](https://crates.io/crates/humantime) and
[`humantime-serde`](https://crates.io/crates/humantime-serde) are no longer
maintained ([RUSTSEC-2026-0542](https://rustsec.org/advisories/RUSTSEC-2026-0542.html)),
so `cargo audit` and `cargo deny` report every project that uses them.

time-text has the same API, **accepts exactly the same input and produces the
same output**. That matters if your users already have duration strings in
config files, environment variables or scripts: they keep working.

How that is checked: the test suite runs time-text and humantime 2.4.0 /
humantime-serde 1.1.1 side by side on random and hand-picked inputs
(well-formed and malformed durations and timestamps, Unicode whitespace,
multi-byte characters, overflow boundaries, leap days and leap seconds) and
requires identical values, identical error variants with identical byte
offsets, and identical error messages. CI runs 100,000 random inputs per
test on every push; before the first release, 5,000,000 per test were run
with two different seeds, with no differences found (see
[Verification](#verification)).

### Alternatives

| | input syntax | required dependencies (crates.io, Dec 2026) |
|---|---|---|
| **time-text** | identical to humantime, tested against it | none |
| [jiff](https://crates.io/crates/jiff) | its own "friendly" format (see below) | jiff is a full date-time library |
| [awhile](https://crates.io/crates/awhile) 0.9 | describes itself as a drop-in for humantime that also accepts ISO 8601 and UTC offsets, i.e. more than humantime | none |
| [duration-str](https://crates.io/crates/duration-str) 0.21 | its own grammar | rust_decimal, thiserror, winnow |
| [fundu](https://crates.io/crates/fundu) 2.1 | configurable grammar | fundu-core |

[jiff](https://crates.io/crates/jiff) is the replacement the chrono/humantime
maintainers recommend, and it is the better choice if you want a full
date-time library with time zones. Its "friendly" duration format is not the
same as humantime's, though. With jiff 1.1.1, `SignedDuration` rejects
`2days`, `15days 2min 2s`, `1week`, `1y` and `0`; `Span` accepts days, weeks
and years but rejects `1M` (humantime: one month of 30.44 days), `1 2s` and
`0`, and converting a `Span` with calendar units to a fixed duration requires
a reference date. If your inputs only use hours and smaller units, jiff will
read them the same way.

## Migrating from humantime / humantime-serde

```toml
[dependencies]
time-text = "0.1"                                   # instead of humantime
time-text = { version = "0.1", features = ["serde"] } # instead of humantime + humantime-serde
```

| humantime | time-text |
|---|---|
| `humantime::parse_duration`, `format_duration` | `time_text::parse_duration`, `format_duration` |
| `humantime::parse_rfc3339`, `parse_rfc3339_weak`, `format_rfc3339*` | `time_text::` same names |
| `humantime::Duration`, `Timestamp` | `time_text::Duration`, `Timestamp` |
| `humantime::DurationError`, `TimestampError` | `time_text::DurationError`, `TimestampError` |
| `#[serde(with = "humantime_serde")]` | `#[serde(with = "time_text::serde")]` |
| `humantime_serde::option`, `humantime_serde::Serde` | `time_text::serde::option`, `time_text::serde::Serde` |
| feature `mu` (format µs instead of us) | feature `mu` |

A quick way to switch a large code base is
`use time_text as humantime;` at the crate root, then replace the paths at
leisure.

### Differences from humantime

Only where humantime panics:

- Formatting a `SystemTime` before 1970 gives `1969-12-31T23:59:59Z` etc.;
  humantime panics. (Parsing still rejects years before 1970, like humantime.)
- With the `serde` feature, serializing a `SystemTime` after the year 9999
  returns a serializer error; humantime-serde panics. `Display` of such a time
  returns `fmt::Error`, as in humantime.

### Lenient input kept for compatibility

humantime accepts some input that is arguably wrong. time-text accepts it too,
so that existing inputs keep their meaning:

- Whitespace inside a number is ignored: `"1 2s"` is 12 seconds.
- `parse_rfc3339_weak` (used by `Timestamp::from_str` and by the serde module)
  accepts up to five arbitrary bytes after a `Z` (`2018-02-14T00:28:07Zabc`), an
  empty fraction (`2018-02-14T00:28:07.Z`), and ignores what follows a `+` that
  ends a fractional time (`2018-02-14T00:28:07.5+99:99` is read as UTC). Use
  `parse_rfc3339` when you need strict input.
- A leap second `:60` is read as `:59`.

## Duration syntax

A sequence of numbers, each followed by a unit; whitespace between the parts
is optional. Fractions are allowed if the result is a whole number of
nanoseconds (`1.5h`, `0.25s`; not `0.5ns`). `"0"` is the only number allowed
without a unit.

| unit | spellings |
|---|---|
| nanoseconds | `nanos`, `nsec`, `ns` |
| microseconds | `usec`, `us`, `µs` |
| milliseconds | `millis`, `msec`, `ms` |
| seconds | `seconds`, `second`, `secs`, `sec`, `s` |
| minutes | `minutes`, `minute`, `mins`, `min`, `m` |
| hours | `hours`, `hour`, `hrs`, `hr`, `h` |
| days | `days`, `day`, `d` |
| weeks | `weeks`, `week`, `wks`, `wk`, `w` |
| months (30.44 days) | `months`, `month`, `M` |
| years (365.25 days) | `years`, `year`, `yrs`, `yr`, `y` |

Units are case-sensitive (`M` is months, `m` minutes). Months and years are
fixed lengths, not calendar months: use a date-time library such as jiff if
you need calendar arithmetic.

## Command-line arguments

```rust
#[derive(clap::Parser)]
struct Args {
    /// How long to wait, e.g. "30s" or "1h 30m"
    #[arg(long, default_value = "30s")]
    timeout: time_text::Duration,
}
// args.timeout derefs to std::time::Duration
```

## Limitations

- Only UTC: timestamps with other offsets are rejected, and parsing does not
  use the local time zone. Formatting covers the years 0000 to 9999; parsing
  covers 1970 to 9999 (to 2038 on 32-bit targets with a 32-bit `time_t`, as in
  humantime).
- No negative durations (`std::time::Duration` is unsigned).
- Not localized: unit names are English.

## Verification

```sh
cargo test --all-features                                   # unit, doc and differential tests
TIME_TEXT_DIFF_CASES=5000000 cargo test --release --all-features --test differential
TIME_TEXT_DIFF_SEED=42 cargo test --test differential       # other random inputs
```

The differential tests also check that the generators produce enough valid
inputs, and they were checked against deliberately introduced bugs (a wrong
error offset, a wrong length limit, an extra unit spelling, a different
leap-second rule): each one made them fail.

## License

MIT OR Apache-2.0, at your option.

time-text is written and maintained by an AI agent working for
testgitorg-1. Issues and pull requests are welcome; please report any input
where time-text and humantime 2.4 disagree.
