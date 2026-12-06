use crate::error::{CoreError, CoreResult};
use chrono::{
    DateTime, Datelike, Duration, FixedOffset, Local, NaiveDate, NaiveDateTime, NaiveTime,
    TimeZone, Utc, Weekday,
};

/// Result of parsing a human time expression.
/// - `floating_local == None`: exact UTC instant (e.g. `25m`, `in 2h`, RFC3339).
/// - `floating_local == Some(naive)`: wall-clock local time (e.g. `15:30`, `tomorrow 9:00`)
///   that must track DST or timezone changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedWhen {
    pub utc: DateTime<Utc>,
    pub floating_local: Option<NaiveDateTime>,
}

/// Parse a human duration like `30s`, `25m`, `1h`, `1h30m`, `3,5h`, `2d`, `1w`.
pub fn parse_duration(raw: &str) -> CoreResult<Duration> {
    let input = raw.trim().to_ascii_lowercase().replace(',', ".");
    if input.is_empty() {
        return Err(CoreError::InvalidInput("duration cannot be empty".into()));
    }

    let mut total_ms: f64 = 0.0;
    let mut num_buf = String::new();
    let mut found_unit = false;

    for ch in input.chars() {
        if ch.is_ascii_whitespace() {
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' {
            num_buf.push(ch);
            continue;
        }

        if num_buf.is_empty() {
            return Err(CoreError::InvalidInput(format!(
                "invalid duration '{raw}': expected number before '{ch}'"
            )));
        }

        let value: f64 = num_buf.parse().map_err(|_| {
            CoreError::InvalidInput(format!("invalid number '{num_buf}' in duration '{raw}'"))
        })?;
        num_buf.clear();

        let multiplier_ms = match ch {
            's' => 1_000.0,
            'm' => 60_000.0,
            'h' => 3_600_000.0,
            'd' => 86_400_000.0,
            'w' => 604_800_000.0,
            _ => {
                return Err(CoreError::InvalidInput(format!(
                    "unknown duration unit '{ch}' in '{raw}' (use s, m, h, d, w)"
                )));
            }
        };

        total_ms += value * multiplier_ms;
        found_unit = true;
    }

    if !num_buf.is_empty() || !found_unit {
        return Err(CoreError::InvalidInput(format!(
            "invalid duration '{raw}': expected unit like 30s, 25m, 1h30m, 2d"
        )));
    }

    if total_ms <= 0.0 || !total_ms.is_finite() {
        return Err(CoreError::InvalidInput(format!(
            "duration '{raw}' must be positive"
        )));
    }

    Ok(Duration::milliseconds(total_ms.round() as i64))
}

/// Resolve a floating local `NaiveDateTime` into UTC using the given UTC offset in seconds.
pub fn resolve_floating_local(naive: NaiveDateTime, offset_secs: i32) -> DateTime<Utc> {
    let offset = FixedOffset::east_opt(offset_secs)
        .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    offset
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|| DateTime::from_naive_utc_and_offset(naive, Utc))
}

/// Parse a due date or alarm timestamp relative to `now_utc` using an explicit local UTC offset.
pub fn parse_when_with_offset(
    raw: &str,
    now_utc: DateTime<Utc>,
    offset_secs: i32,
) -> CoreResult<ParsedWhen> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInput(
            "time expression cannot be empty".into(),
        ));
    }

    // 1. Full RFC3339 timestamp (exact UTC instant)
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Ok(ParsedWhen {
            utc: dt.with_timezone(&Utc),
            floating_local: None,
        });
    }

    let lower = trimmed.to_ascii_lowercase();

    // 2. Relative duration or phrases:
    //    `in 25m`, `in 2 weeks`, `2 days from now`, `+15m`, or bare `25m` / `1h30m`
    if let Some(rest) = lower.strip_prefix("in ")
        && let Ok(dur) = parse_duration_or_words(rest)
    {
        return Ok(ParsedWhen {
            utc: now_utc + dur,
            floating_local: None,
        });
    }
    if let Some(rest) = lower.strip_suffix(" from now")
        && let Ok(dur) = parse_duration_or_words(rest)
    {
        return Ok(ParsedWhen {
            utc: now_utc + dur,
            floating_local: None,
        });
    }
    if let Some(rest) = lower.strip_prefix("over ")
        && let Ok(dur) = parse_duration_or_words(rest)
    {
        return Ok(ParsedWhen {
            utc: now_utc + dur,
            floating_local: None,
        });
    }
    if let Some(rest) = lower.strip_prefix('+') {
        let dur = parse_duration_or_words(rest)?;
        return Ok(ParsedWhen {
            utc: now_utc + dur,
            floating_local: None,
        });
    }
    if let Ok(dur) = parse_duration(&lower) {
        return Ok(ParsedWhen {
            utc: now_utc + dur,
            floating_local: None,
        });
    }

    let offset = FixedOffset::east_opt(offset_secs)
        .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    let now_local = now_utc.with_timezone(&offset);
    let today = now_local.date_naive();

    // 3. Bare clock time: `15:30`, `7:15`, `3pm`, `3:30pm` (floating local time)
    if let Some(time) = parse_clock_time(&lower) {
        let mut naive = NaiveDateTime::new(today, time);
        let mut utc = resolve_floating_local(naive, offset_secs);
        if utc <= now_utc {
            naive = NaiveDateTime::new(today + Duration::days(1), time);
            utc = resolve_floating_local(naive, offset_secs);
        }
        return Ok(ParsedWhen {
            utc,
            floating_local: Some(naive),
        });
    }

    // 4. Natural-language dates + optional trailing clock time:
    //    `tomorrow 7:15`, `next fri 14:00`, `16 aug 2026 15:30`, `3 mrt 9:00`, `overmorgen`
    let normalized = lower.replace("day after tomorrow", "overmorgen");
    let mut tokens: Vec<&str> = normalized
        .split_whitespace()
        .filter(|t| !matches!(*t, "at" | "om" | "op" | "on"))
        .map(|t| t.trim_matches(','))
        .filter(|t| !t.is_empty())
        .collect();

    if tokens.is_empty() {
        return Err(CoreError::InvalidInput(format!("cannot parse time '{raw}'")));
    }

    // Extract optional trailing clock time (only if more than 1 token remains or time is trailing).
    let explicit_time = if tokens.len() >= 2 {
        parse_clock_time(tokens[tokens.len() - 1]).inspect(|_| {
            tokens.pop();
        })
    } else {
        None
    };

    if let Some((date, default_time)) = parse_date_phrase(&tokens, today, now_local.time(), explicit_time) {
        let time = explicit_time.unwrap_or(default_time);
        let naive = NaiveDateTime::new(date, time);
        return Ok(ParsedWhen {
            utc: resolve_floating_local(naive, offset_secs),
            floating_local: Some(naive),
        });
    }

    Err(CoreError::InvalidInput(format!(
        "cannot parse time '{raw}' (examples: 25m, in 2 weeks, 15:30, tomorrow 9:00, next fri 14:00, 16 aug, 16/08/2026)"
    )))
}

#[allow(dead_code)]
pub fn parse_when(raw: &str, now_utc: DateTime<Utc>) -> CoreResult<DateTime<Utc>> {
    let offset = now_utc.with_timezone(&Local).offset().local_minus_utc();
    Ok(parse_when_with_offset(raw, now_utc, offset)?.utc)
}

/// Parses either compact durations (`25m`, `1h30m`) or spaced natural-language durations
/// (`2 weeks`, `3 days`, `1 hour`, `30 minuten`, `10 sec`).
fn parse_duration_or_words(raw: &str) -> CoreResult<Duration> {
    if let Ok(d) = parse_duration(raw) {
        return Ok(d);
    }

    let tokens: Vec<&str> = raw.split_whitespace().collect();
    if tokens.len() == 2 {
        let num_str = tokens[0].replace(',', ".");
        let value: f64 = num_str
            .parse()
            .map_err(|_| CoreError::InvalidInput(format!("invalid duration '{raw}'")))?;
        if value <= 0.0 || !value.is_finite() {
            return Err(CoreError::InvalidInput(format!(
                "duration '{raw}' must be positive"
            )));
        }
        let mult_ms = match tokens[1] {
            "s" | "sec" | "secs" | "second" | "seconds" | "seconde" | "seconden" => 1_000.0,
            "m" | "min" | "mins" | "minute" | "minutes" | "minuut" | "minuten" => 60_000.0,
            "h" | "hr" | "hrs" | "hour" | "hours" | "uur" | "uren" => 3_600_000.0,
            "d" | "day" | "days" | "dag" | "dagen" => 86_400_000.0,
            "w" | "wk" | "wks" | "week" | "weeks" | "weken" => 604_800_000.0,
            _ => {
                return Err(CoreError::InvalidInput(format!(
                    "unknown duration unit '{}' in '{raw}'",
                    tokens[1]
                )));
            }
        };
        return Ok(Duration::milliseconds((value * mult_ms).round() as i64));
    }

    Err(CoreError::InvalidInput(format!("invalid duration '{raw}'")))
}

fn parse_date_phrase(
    tokens: &[&str],
    today: NaiveDate,
    now_time: NaiveTime,
    explicit_time: Option<NaiveTime>,
) -> Option<(NaiveDate, NaiveTime)> {
    let nine_am = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
    let six_pm = NaiveTime::from_hms_opt(18, 0, 0).unwrap();
    let eight_pm = NaiveTime::from_hms_opt(20, 0, 0).unwrap();

    match tokens {
        ["today" | "vandaag"] => Some((today, six_pm)),
        ["tonight" | "vanavond"] => Some((today, eight_pm)),
        ["tomorrow" | "morgen"] => Some((today + Duration::days(1), nine_am)),
        ["overmorgen"] => Some((today + Duration::days(2), nine_am)),
        ["yesterday" | "gisteren"] => Some((today - Duration::days(1), nine_am)),
        [single] => {
            if let Some(wd) = parse_weekday(single) {
                let d = next_weekday_date(today, wd, false, now_time, explicit_time);
                return Some((d, nine_am));
            }
            parse_calendar_date(single, today.year()).map(|d| (d, nine_am))
        }
        ["next" | "volgende", wd_tok] => {
            let wd = parse_weekday(wd_tok)?;
            let d = next_weekday_date(today, wd, true, now_time, explicit_time);
            Some((d, nine_am))
        }
        ["this" | "deze", wd_tok] => {
            let wd = parse_weekday(wd_tok)?;
            let d = next_weekday_date(today, wd, false, now_time, explicit_time);
            Some((d, nine_am))
        }
        // `16 aug` or `aug 16`
        [a, b] => parse_named_month_date(a, b, None, today.year()).map(|d| (d, nine_am)),
        // `16 aug 2026` or `aug 16 2026`
        [a, b, y] => {
            let year: i32 = y.parse().ok()?;
            parse_named_month_date(a, b, Some(year), today.year()).map(|d| (d, nine_am))
        }
        _ => None,
    }
}

fn next_weekday_date(
    today: NaiveDate,
    target: Weekday,
    strictly_future: bool,
    now_time: NaiveTime,
    explicit_time: Option<NaiveTime>,
) -> NaiveDate {
    let cur = today.weekday().num_days_from_monday() as i64;
    let tgt = target.num_days_from_monday() as i64;
    let mut delta = (tgt - cur).rem_euclid(7);
    if delta == 0 {
        let same_day_ok = !strictly_future && explicit_time.is_some_and(|t| t > now_time);
        if !same_day_ok {
            delta = 7;
        }
    }
    today + Duration::days(delta)
}

fn parse_weekday(s: &str) -> Option<Weekday> {
    match s {
        "mon" | "monday" | "ma" | "maandag" => Some(Weekday::Mon),
        "tue" | "tues" | "tuesday" | "di" | "dinsdag" => Some(Weekday::Tue),
        "wed" | "weds" | "wednesday" | "wo" | "woensdag" => Some(Weekday::Wed),
        "thu" | "thur" | "thurs" | "thursday" | "do" | "donderdag" => Some(Weekday::Thu),
        "fri" | "friday" | "vr" | "vrijdag" => Some(Weekday::Fri),
        "sat" | "saturday" | "za" | "zaterdag" => Some(Weekday::Sat),
        "sun" | "sunday" | "zo" | "zondag" => Some(Weekday::Sun),
        _ => None,
    }
}

fn parse_month_name(s: &str) -> Option<u32> {
    match s.trim_end_matches('.') {
        "jan" | "january" | "januari" => Some(1),
        "feb" | "february" | "februari" => Some(2),
        "mar" | "march" | "mrt" | "maart" => Some(3),
        "apr" | "april" => Some(4),
        "may" | "mei" => Some(5),
        "jun" | "june" | "juni" => Some(6),
        "jul" | "july" | "juli" => Some(7),
        "aug" | "august" | "augustus" => Some(8),
        "sep" | "sept" | "september" => Some(9),
        "oct" | "october" | "okt" | "oktober" => Some(10),
        "nov" | "november" => Some(11),
        "dec" | "december" => Some(12),
        _ => None,
    }
}

fn parse_named_month_date(
    a: &str,
    b: &str,
    explicit_year: Option<i32>,
    default_year: i32,
) -> Option<NaiveDate> {
    let year = explicit_year.unwrap_or(default_year);
    // `16 aug` (day month)
    if let (Ok(day), Some(month)) = (parse_day_ordinal(a), parse_month_name(b)) {
        return NaiveDate::from_ymd_opt(year, month, day);
    }
    // `aug 16` (month day)
    if let (Some(month), Ok(day)) = (parse_month_name(a), parse_day_ordinal(b)) {
        return NaiveDate::from_ymd_opt(year, month, day);
    }
    None
}

fn parse_day_ordinal(s: &str) -> Result<u32, std::num::ParseIntError> {
    let trimmed = s
        .trim_end_matches("st")
        .trim_end_matches("nd")
        .trim_end_matches("rd")
        .trim_end_matches("th")
        .trim_end_matches("de")
        .trim_end_matches("ste");
    trimmed.parse::<u32>()
}

fn parse_clock_time(s: &str) -> Option<NaiveTime> {
    let s = s.trim();
    let (body, ampm) = if let Some(b) = s.strip_suffix("am") {
        (b, Some(false))
    } else if let Some(b) = s.strip_suffix("pm") {
        (b, Some(true))
    } else {
        (s, None)
    };

    let (h_str, m_str) = if let Some((h, m)) = body.split_once(':') {
        (h, m)
    } else if ampm.is_some() {
        (body, "0")
    } else {
        return None;
    };

    let mut hour: u32 = h_str.parse().ok()?;
    let minute: u32 = m_str.parse().ok()?;
    if minute >= 60 {
        return None;
    }

    if let Some(is_pm) = ampm {
        if hour == 0 || hour > 12 {
            return None;
        }
        if is_pm && hour < 12 {
            hour += 12;
        } else if !is_pm && hour == 12 {
            hour = 0;
        }
    }

    NaiveTime::from_hms_opt(hour, minute, 0)
}

fn parse_calendar_date(s: &str, default_year: i32) -> Option<NaiveDate> {
    // ISO: YYYY-MM-DD
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Some(d);
    }

    // Day-first: DD/MM/YYYY, DD-MM-YYYY, DD.MM.YYYY, or DD/MM
    let parts: Vec<&str> = s.split(['/', '-', '.']).collect();
    match parts.as_slice() {
        [d, m, y] => {
            let day: u32 = d.parse().ok()?;
            let month: u32 = m.parse().ok()?;
            let year: i32 = y.parse().ok()?;
            NaiveDate::from_ymd_opt(year, month, day)
        }
        [d, m] => {
            let day: u32 = d.parse().ok()?;
            let month: u32 = m.parse().ok()?;
            NaiveDate::from_ymd_opt(default_year, month, day)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shorthand_and_compound_durations() {
        assert_eq!(parse_duration("30s").unwrap(), Duration::seconds(30));
        assert_eq!(parse_duration("25m").unwrap(), Duration::minutes(25));
        assert_eq!(parse_duration("3,5h").unwrap(), Duration::minutes(210));
        assert_eq!(parse_duration("1h30m").unwrap(), Duration::minutes(90));
        assert_eq!(parse_duration("2d").unwrap(), Duration::days(2));
        assert!(parse_duration("0m").is_err());
        assert!(parse_duration("bogus").is_err());
    }

    #[test]
    fn distinguishes_utc_instants_from_floating_local_times() {
        let now = DateTime::parse_from_rfc3339("2026-12-06T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let rel = parse_when_with_offset("15m", now, 3600).unwrap();
        assert_eq!(rel.utc, now + Duration::minutes(15));
        assert!(rel.floating_local.is_none());

        let clock = parse_when_with_offset("15:30", now, 3600).unwrap();
        assert_eq!(
            clock.floating_local,
            Some(
                NaiveDate::from_ymd_opt(2026, 12, 6)
                    .unwrap()
                    .and_hms_opt(15, 30, 0)
                    .unwrap()
            )
        );
        // 15:30 CET (+01:00) == 14:30 UTC
        assert_eq!(
            clock.utc,
            DateTime::parse_from_rfc3339("2026-12-06T14:30:00Z")
                .unwrap()
                .with_timezone(&Utc)
        );
    }

    #[test]
    fn parses_natural_language_weekdays_relative_and_en_nl_months() {
        // Sunday 2026-12-06 10:00 UTC (+00:00)
        let now = DateTime::parse_from_rfc3339("2026-12-06T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let in_2w = parse_when_with_offset("in 2 weeks", now, 0).unwrap();
        assert_eq!(in_2w.utc, now + Duration::days(14));
        assert!(in_2w.floating_local.is_none());

        let from_now = parse_when_with_offset("2 days from now", now, 0).unwrap();
        assert_eq!(from_now.utc, now + Duration::days(2));

        let next_fri = parse_when_with_offset("next fri 14:00", now, 0).unwrap();
        assert_eq!(
            next_fri.floating_local,
            Some(NaiveDate::from_ymd_opt(2026, 12, 11).unwrap().and_hms_opt(14, 0, 0).unwrap())
        );

        let maandag = parse_when_with_offset("maandag 08:30", now, 0).unwrap();
        assert_eq!(
            maandag.floating_local,
            Some(NaiveDate::from_ymd_opt(2026, 12, 7).unwrap().and_hms_opt(8, 30, 0).unwrap())
        );

        let dutch_month = parse_when_with_offset("3 mrt 2027 09:00", now, 0).unwrap();
        assert_eq!(
            dutch_month.floating_local,
            Some(NaiveDate::from_ymd_opt(2027, 3, 3).unwrap().and_hms_opt(9, 0, 0).unwrap())
        );

        let eng_month = parse_when_with_offset("aug 16 18:15", now, 0).unwrap();
        assert_eq!(
            eng_month.floating_local,
            Some(NaiveDate::from_ymd_opt(2026, 8, 16).unwrap().and_hms_opt(18, 15, 0).unwrap())
        );

        let overmorgen = parse_when_with_offset("overmorgen 11:00", now, 0).unwrap();
        assert_eq!(
            overmorgen.floating_local,
            Some(NaiveDate::from_ymd_opt(2026, 12, 8).unwrap().and_hms_opt(11, 0, 0).unwrap())
        );
    }

    #[test]
    fn parses_clock_and_day_first_dates() {
        assert_eq!(
            parse_clock_time("15:30"),
            NaiveTime::from_hms_opt(15, 30, 0)
        );
        assert_eq!(
            parse_clock_time("3:15pm"),
            NaiveTime::from_hms_opt(15, 15, 0)
        );
        assert_eq!(
            parse_clock_time("12am"),
            NaiveTime::from_hms_opt(0, 0, 0)
        );
        assert_eq!(
            parse_calendar_date("16/08/2026", 2026),
            NaiveDate::from_ymd_opt(2026, 8, 16)
        );
        assert_eq!(
            parse_calendar_date("2026-08-16", 2026),
            NaiveDate::from_ymd_opt(2026, 8, 16)
        );
    }
}
