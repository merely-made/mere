//! Times, dates and durations. A text keeps every property that XSD gives the value, so also the time zone.

use super::numbers::{decimal, digits};
use super::{Family, Reading};

type Read<T> = Result<T, Reading>;

const NO_TIME: Reading = Reading::IllTyped;

pub(super) fn read(family: Family, text: &str) -> Read<String> {
    let mut rest = Rest(text);
    let read = match family {
        Family::DateTime => {
            let mut day = rest.date()?;
            rest.mark("T")?;
            let (time, midnight) = rest.time()?;
            if midnight {
                day.pass()?;
            }
            format!("{}T{time}", day.text())
        },
        Family::Time => rest.time()?.0,
        Family::Date => rest.date()?.text(),
        Family::Year => rest.year()?,
        Family::YearMonth => {
            let year = rest.year()?;
            rest.mark("-")?;
            format!("{year}-{:02}", rest.two(1, 12)?)
        },
        Family::MonthDay => {
            rest.mark("--")?;
            let month = rest.two(1, 12)?;
            rest.mark("-")?;
            // The year is not named, so it can be a leap year.
            let day = rest.two(1, days(month, true))?;
            format!("--{month:02}-{day:02}")
        },
        Family::Month => {
            rest.mark("--")?;
            format!("--{:02}", rest.two(1, 12)?)
        },
        Family::Day => {
            rest.mark("---")?;
            format!("---{:02}", rest.two(1, 31)?)
        },
        Family::Duration => return duration(text),
        _ => return Err(NO_TIME),
    };
    Ok(read + &rest.zone()?)
}

/// What is not read yet.
struct Rest<'a>(&'a str);

impl Rest<'_> {
    fn mark(&mut self, mark: &str) -> Read<()> {
        self.0 = self.0.strip_prefix(mark).ok_or(NO_TIME)?;
        Ok(())
    }

    /// Two digits that are a number within the bounds.
    fn two(&mut self, least: u8, most: u8) -> Read<u8> {
        let (two, rest) = self.0.split_at_checked(2).ok_or(NO_TIME)?;
        let number = digits(two).then(|| two.parse().ok()).flatten();
        self.0 = rest;
        number
            .filter(|number| (least..=most).contains(number))
            .ok_or(NO_TIME)
    }

    fn year(&mut self) -> Read<String> {
        let unsigned = self.0.strip_prefix('-').unwrap_or(self.0);
        let end = unsigned.find(|c: char| !c.is_ascii_digit());
        let (year, rest) = unsigned.split_at(end.unwrap_or(unsigned.len()));
        if year.len() < 4 || year.len() > 4 && year.starts_with('0') {
            return Err(NO_TIME);
        }
        let sign = if self.0.starts_with('-') && year != "0000" { "-" } else { "" };
        self.0 = rest;
        Ok(format!("{sign}{year}"))
    }

    fn date(&mut self) -> Read<Date> {
        let year = self.year()?;
        self.mark("-")?;
        let month = self.two(1, 12)?;
        self.mark("-")?;
        let day = self.two(1, days(month, leap(&year)))?;
        Ok(Date { year, month, day })
    }

    /// The time, and whether it was the midnight at the end of the day.
    fn time(&mut self) -> Read<(String, bool)> {
        let hour = self.two(0, 24)?;
        self.mark(":")?;
        let minute = self.two(0, 59)?;
        self.mark(":")?;
        let second = self.two(0, 59)?;
        let mut part = "";
        if let Some(rest) = self.0.strip_prefix('.') {
            let end = rest.find(|c: char| !c.is_ascii_digit());
            let (digits, rest) = rest.split_at(end.unwrap_or(rest.len()));
            if digits.is_empty() {
                return Err(NO_TIME);
            }
            part = digits.trim_end_matches('0');
            self.0 = rest;
        }
        if hour == 24 && !(minute == 0 && second == 0 && part.is_empty()) {
            return Err(NO_TIME);
        }
        let point = if part.is_empty() { "" } else { "." };
        let time = format!("{:02}:{minute:02}:{second:02}{point}{part}", hour % 24);
        Ok((time, hour == 24))
    }

    /// The rest, which can only be a time zone.
    fn zone(mut self) -> Read<String> {
        if self.0.is_empty() {
            return Ok(String::new());
        }
        if self.0 == "Z" {
            return Ok("Z".to_owned());
        }
        let sign = if self.0.starts_with('-') { "-" } else { "+" };
        self.mark(sign)?;
        let hours = self.two(0, 14)?;
        self.mark(":")?;
        let minutes = self.two(0, if hours == 14 { 0 } else { 59 })?;
        if !self.0.is_empty() {
            return Err(NO_TIME);
        }
        Ok(match (hours, minutes) {
            (0, 0) => "Z".to_owned(),
            _ => format!("{sign}{hours:02}:{minutes:02}"),
        })
    }
}

struct Date {
    year: String,
    month: u8,
    day: u8,
}

impl Date {
    fn text(&self) -> String {
        format!("{}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Goes on to the next day.
    fn pass(&mut self) -> Read<()> {
        self.day += 1;
        if self.day > days(self.month, leap(&self.year)) {
            (self.day, self.month) = (1, self.month + 1);
        }
        if self.month > 12 {
            self.month = 1;
            let year: i128 = self.year.parse().map_err(|_| Reading::Unknown)?;
            let next = year.checked_add(1).ok_or(Reading::Unknown)?;
            let sign = if next < 0 { "-" } else { "" };
            self.year = format!("{sign}{:04}", next.unsigned_abs());
        }
        Ok(())
    }
}

fn days(month: u8, leap: bool) -> u8 {
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The last four digits decide, since 400 divides 10,000.
fn leap(year: &str) -> bool {
    let year: u16 = year[year.len() - 4..].parse().unwrap_or_default();
    year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400)
}

/// The months and the seconds, which are the two parts that XSD gives a duration.
fn duration(text: &str) -> Read<String> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let amounts = unsigned.strip_prefix('P').ok_or(NO_TIME)?;
    let (date, time) = match amounts.split_once('T') {
        Some((_, "")) => return Err(NO_TIME),
        Some((date, time)) => (date, time),
        None if amounts.is_empty() => return Err(NO_TIME),
        None => (amounts, ""),
    };
    let [years, months, days] = units(date, *b"YMD").ok_or(NO_TIME)?;
    let [hours, minutes, seconds] = units(time, *b"HMS").ok_or(NO_TIME)?;
    let seconds = decimal(seconds).ok_or(NO_TIME)?;
    let (seconds, part) = seconds.split_once('.').unwrap_or((&seconds, ""));
    let months = sum([(years, 12), (months, 1), ("0", 0), ("0", 0)])?;
    let seconds = sum([(days, 86_400), (hours, 3_600), (minutes, 60), (seconds, 1)])?;
    let nothing = months == 0 && seconds == 0 && part.is_empty();
    let sign = if text.starts_with('-') && !nothing { "-" } else { "" };
    let point = if part.is_empty() { "" } else { "." };
    Ok(format!("{sign}{months} {seconds}{point}{part}"))
}

/// Whether a duration names years or months.
pub(super) fn has_months(text: &str) -> bool {
    text.split('T').next().unwrap_or(text).contains(['Y', 'M'])
}

/// The amount in front of each unit. The units come in their order, and any can be missing.
fn units(mut text: &str, units: [u8; 3]) -> Option<[&str; 3]> {
    let mut amounts = ["0"; 3];
    let mut next = 0;
    while !text.is_empty() {
        let end = text.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let unit = text.as_bytes()[end];
        let at = next + units[next..].iter().position(|other| *other == unit)?;
        amounts[at] = &text[..end];
        if unit != b'S' && !digits(amounts[at]) {
            return None;
        }
        (next, text) = (at + 1, &text[end + 1..]);
    }
    Some(amounts)
}

fn sum(amounts: [(&str, i128); 4]) -> Read<i128> {
    amounts.into_iter().try_fold(0_i128, |sum, (amount, size)| {
        let amount: Option<i128> = amount.parse().ok();
        amount
            .and_then(|amount| amount.checked_mul(size)?.checked_add(sum))
            .ok_or(Reading::Unknown)
    })
}
