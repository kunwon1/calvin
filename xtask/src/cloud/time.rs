// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Times as OVH writes them and as server names carry them, without a
//! calendar library: seconds since 1970 began, in UTC.

pub const MINUTE: i64 = 60;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;

/// How a server's name begins, before its deadline.
pub const PREFIX: &str = "calvin-until-";

/// The name for a server that should be gone at `deadline`.
pub fn name(deadline: i64) -> String {
    let (year, month, day) = civil(deadline.div_euclid(DAY));
    let minutes = deadline.rem_euclid(DAY) / MINUTE;
    format!(
        "{PREFIX}{year:04}{month:02}{day:02}T{:02}{:02}Z",
        minutes / 60,
        minutes % 60
    )
}

/// The date of a day counted from 1970, the reverse of [`date`].
pub fn civil(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The deadline written in a server's name, if it has one.
pub fn deadline(name: &str) -> Option<i64> {
    let stamp = name.strip_prefix(PREFIX)?;
    let bytes = stamp.as_bytes();
    if bytes.len() != 14 || bytes[8] != b'T' || bytes[13] != b'Z' {
        return None;
    }
    let field = |from: usize, to: usize| -> Option<i64> {
        let text = stamp.get(from..to)?;
        text.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| text.parse().ok())?
    };
    let (hour, minute) = (field(9, 11)?, field(11, 13)?);
    let date = date(field(0, 4)?, field(4, 6)?, field(6, 8)?)?;
    (hour < 24 && minute < 60).then_some(date * DAY + hour * HOUR + minute * MINUTE)
}

/// Reads a time like `2026-12-20T00:31:29.969838-05:00` or one ending in `Z`.
pub fn moment(text: &str) -> Option<i64> {
    let number = |from: usize, to: usize| -> Option<i64> {
        let part = text.get(from..to)?;
        part.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let bytes = text.as_bytes();
    let marks = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if marks.iter().any(|&(at, mark)| bytes.get(at) != Some(&mark)) {
        return None;
    }
    let day = date(number(0, 4)?, number(5, 7)?, number(8, 10)?)?;
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let mut rest = text.get(19..)?;
    if let Some(fraction) = rest.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        rest = &fraction[digits..];
    }
    let offset = match rest.as_bytes() {
        [b'Z'] => 0,
        [sign @ (b'+' | b'-'), _, _, b':', _, _] => {
            let hours = rest.get(1..3)?.parse::<i64>().ok()?;
            let minutes = rest.get(4..6)?.parse::<i64>().ok()?;
            let size = hours * HOUR + minutes * MINUTE;
            if *sign == b'+' { size } else { -size }
        }
        _ => return None,
    };
    Some(day * DAY + hour * HOUR + minute * MINUTE + second - offset)
}

/// Days since 1970 began, for a date that exists.
///
/// The arithmetic counts years from March, so that the leap day falls last.
pub fn date(year: i64, month: i64, day: i64) -> Option<i64> {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let length = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=length).contains(&day) {
        return None;
    }
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let shifted = (month + 9) % 12;
    let of_year = (153 * shifted + 2) / 5 + day - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    Some(era * 146_097 + of_era_days - 719_468)
}

/// A length of time for people: `2h 05m`, or `7m` under an hour.
pub fn span(seconds: i64) -> String {
    let minutes = seconds.max(0) / MINUTE;
    if minutes < 60 {
        format!("{minutes}m")
    } else {
        format!("{}h {:02}m", minutes / 60, minutes % 60)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// 2026-12-20 19:30 UTC.
    pub const EVENING: i64 = 1_797_795_000;

    #[test]
    fn dates_and_days_agree() {
        assert_eq!(date(1970, 1, 1), Some(0));
        assert_eq!(date(2000, 3, 1), Some(11_017));
        assert_eq!(date(2026, 12, 20), Some(EVENING.div_euclid(DAY)));
        assert_eq!(date(1969, 12, 31), Some(-1));
        for day in [-800_000, -1, 0, 59, 60, 11_016, 20_442, 400_000] {
            let (year, month, day_of_month) = civil(day);
            assert_eq!(date(year, month, day_of_month), Some(day));
        }
        assert_eq!(date(2024, 2, 29), Some(19_782));
        for (year, month, day) in [(2026, 2, 29), (1900, 2, 29), (2026, 4, 31), (2026, 13, 1)] {
            assert_eq!(date(year, month, day), None);
        }
        assert_eq!(date(2026, 1, 0), None);
        assert!(date(2000, 2, 29).is_some());
    }

    #[test]
    fn reads_the_times_ovh_writes() {
        assert_eq!(moment("2026-12-20T19:30:00Z"), Some(EVENING));
        assert_eq!(moment("2026-12-20T14:30:00.969838-05:00"), Some(EVENING));
        assert_eq!(moment("2026-12-21T01:00:00+05:30"), Some(EVENING));
        for wrong in [
            "",
            "2026-12-20",
            "2026-12-20T19:30:00",
            "2026-12-20T19:30:00+05",
            "2026-12-20T24:00:00Z",
            "2026-12-20T19:60:00Z",
            "2026-12-20T19:30:61Z",
            "2026-02-30T19:30:00Z",
            "2026/12/20T19:30:00Z",
            "2026-1a-20T19:30:00Z",
            "2026-12-20T19:30:00Zz",
            "2026-12-20T19:30:00+x5:00",
            "2026-12-20T19:30:00+05:x0",
        ] {
            assert_eq!(moment(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn names_carry_deadlines() {
        assert_eq!(name(EVENING), "calvin-until-20261220T1930Z");
        assert_eq!(deadline("calvin-until-20261220T1930Z"), Some(EVENING));
        assert_eq!(deadline(&name(EVENING + 59)), Some(EVENING));
        for other in [
            "calvin-dev-box",
            "calvin-until-20261220T1930",
            "calvin-until-20261220X1930Z",
            "calvin-until-20261220T2460Z",
            "calvin-until-20261220T2400Z",
            "calvin-until-20261232T1930Z",
            "calvin-until-2026122aT1930Z",
            "calvin-until-+2026122T1930Z",
        ] {
            assert_eq!(deadline(other), None, "{other}");
        }
    }

    #[test]
    fn spans_read_well() {
        assert_eq!(span(-5), "0m");
        assert_eq!(span(7 * MINUTE + 59), "7m");
        assert_eq!(span(2 * HOUR + 5 * MINUTE), "2h 05m");
        assert_eq!(span(3 * DAY), "72h 00m");
    }
}
