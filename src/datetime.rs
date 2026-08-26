//! A minimal `datetime.datetime` stand-in.
//!
//! `tests/test_elaborate.py` builds datetimes, round-trips them through
//! `timestamp()` / `fromtimestamp()` and parses them with `strptime`, so the
//! port needs those four operations with identical semantics.
//!
//! Like `datetime.datetime`, values here are naive (no tzinfo). `timestamp()`
//! and `fromtimestamp()` are exact inverses of each other, which is the only
//! property the original tests depend on.

use crate::error::{Error, Result};

/// `datetime.datetime` - a naive date/time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DateTime {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub microsecond: i64,
}

impl DateTime {
    /// `datetime(year, month, day, hour=0, minute=0, second=0, microsecond=0)`
    pub fn new(
        year: i64,
        month: i64,
        day: i64,
        hour: i64,
        minute: i64,
        second: i64,
        microsecond: i64,
    ) -> Result<DateTime> {
        if !(1..=9999).contains(&year) {
            return Err(Error::value_error("year is out of range"));
        }
        if !(1..=12).contains(&month) {
            return Err(Error::value_error("month must be in 1..12"));
        }
        if day < 1 || day > days_in_month(year, month) {
            return Err(Error::value_error("day is out of range for month"));
        }
        if !(0..=23).contains(&hour) {
            return Err(Error::value_error("hour must be in 0..23"));
        }
        if !(0..=59).contains(&minute) {
            return Err(Error::value_error("minute must be in 0..59"));
        }
        if !(0..=59).contains(&second) {
            return Err(Error::value_error("second must be in 0..59"));
        }
        if !(0..=999_999).contains(&microsecond) {
            return Err(Error::value_error("microsecond must be in 0..999999"));
        }
        Ok(DateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
            microsecond,
        })
    }

    /// `datetime(y, m, d)` - the common three-argument form.
    pub fn ymd(year: i64, month: i64, day: i64) -> Result<DateTime> {
        DateTime::new(year, month, day, 0, 0, 0, 0)
    }

    /// `dt.timestamp()` - seconds since the Unix epoch.
    pub fn timestamp(&self) -> f64 {
        let days = days_from_civil(self.year, self.month, self.day);
        let secs = days * 86_400 + self.hour * 3_600 + self.minute * 60 + self.second;
        secs as f64 + (self.microsecond as f64) / 1_000_000.0
    }

    /// `datetime.fromtimestamp(ts)` - the exact inverse of `timestamp()`.
    pub fn from_timestamp(ts: f64) -> Result<DateTime> {
        let whole = ts.floor();
        let mut micro = ((ts - whole) * 1_000_000.0).round() as i64;
        let mut secs = whole as i64;
        if micro >= 1_000_000 {
            micro -= 1_000_000;
            secs += 1;
        }
        let days = secs.div_euclid(86_400);
        let rem = secs.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        DateTime::new(year, month, day, rem / 3_600, (rem % 3_600) / 60, rem % 60, micro)
    }

    /// `dt.strftime(fmt)` for the directives used by the test-suite.
    pub fn strftime(&self, fmt: &str) -> String {
        let mut out = String::new();
        let chars: Vec<char> = fmt.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '%' && i + 1 < chars.len() {
                match chars[i + 1] {
                    'Y' => out.push_str(&format!("{:04}", self.year)),
                    'm' => out.push_str(&format!("{:02}", self.month)),
                    'd' => out.push_str(&format!("{:02}", self.day)),
                    'H' => out.push_str(&format!("{:02}", self.hour)),
                    'M' => out.push_str(&format!("{:02}", self.minute)),
                    'S' => out.push_str(&format!("{:02}", self.second)),
                    'f' => out.push_str(&format!("{:06}", self.microsecond)),
                    '%' => out.push('%'),
                    other => {
                        out.push('%');
                        out.push(other);
                    }
                }
                i += 2;
            } else {
                out.push(chars[i]);
                i += 1;
            }
        }
        out
    }

    /// `datetime.strptime(s, fmt)`.
    ///
    /// Like CPython, the *whole* string must be consumed, otherwise a
    /// `ValueError` ("unconverted data remains") is raised.
    pub fn strptime(s: &str, fmt: &str) -> Result<DateTime> {
        let text: Vec<char> = s.chars().collect();
        let pat: Vec<char> = fmt.chars().collect();
        let (mut year, mut month, mut day) = (1900_i64, 1_i64, 1_i64);
        let (mut hour, mut minute, mut second, mut micro) = (0_i64, 0_i64, 0_i64, 0_i64);
        let mut ti = 0_usize;
        let mut pi = 0_usize;

        while pi < pat.len() {
            if pat[pi] == '%' && pi + 1 < pat.len() {
                let directive = pat[pi + 1];
                pi += 2;
                if directive == '%' {
                    if ti >= text.len() || text[ti] != '%' {
                        return Err(unconverted(s, fmt));
                    }
                    ti += 1;
                    continue;
                }
                let width = match directive {
                    'Y' => 4,
                    'f' => 6,
                    'm' | 'd' | 'H' | 'M' | 'S' => 2,
                    _ => return Err(Error::value_error(format!("'{}' is a bad directive", directive))),
                };
                // `%Y` and `%f` are fixed-width; the rest accept one or two digits.
                let fixed = matches!(directive, 'Y' | 'f');
                let value = read_number(&text, &mut ti, width, fixed).ok_or_else(|| unconverted(s, fmt))?;
                match directive {
                    'Y' => year = value,
                    'm' => month = value,
                    'd' => day = value,
                    'H' => hour = value,
                    'M' => minute = value,
                    'S' => second = value,
                    'f' => micro = value,
                    _ => unreachable!(),
                }
            } else {
                if ti >= text.len() || text[ti] != pat[pi] {
                    return Err(unconverted(s, fmt));
                }
                ti += 1;
                pi += 1;
            }
        }

        if ti != text.len() {
            return Err(Error::value_error(format!(
                "unconverted data remains: {}",
                text[ti..].iter().collect::<String>()
            )));
        }
        DateTime::new(year, month, day, hour, minute, second, micro)
    }
}

fn unconverted(s: &str, fmt: &str) -> Error {
    Error::value_error(format!("time data '{}' does not match format '{}'", s, fmt))
}

fn read_number(text: &[char], ti: &mut usize, width: usize, fixed: bool) -> Option<i64> {
    let mut digits = String::new();
    while digits.len() < width && *ti < text.len() && text[*ti].is_ascii_digit() {
        digits.push(text[*ti]);
        *ti += 1;
    }
    if digits.is_empty() || (fixed && digits.len() != width) {
        return None;
    }
    digits.parse::<i64>().ok()
}

/// `str(dt)` - `datetime.__str__` (ISO 8601 with a space separator).
impl std::fmt::Display for DateTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )?;
        if self.microsecond != 0 {
            write!(f, ".{:06}", self.microsecond)?;
        }
        Ok(())
    }
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of [`days_from_civil`].
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}
