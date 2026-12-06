use crate::error::{CoreError, CoreResult};
use chrono::{
    DateTime, Datelike, Duration, FixedOffset, Local, NaiveDate, NaiveDateTime, NaiveTime,
    TimeZone, Utc,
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

    // 2. Relative duration: `in 25m`, `+15m`, or bare `25m` / `1h30m` (exact UTC instant)
    if let Some(rest) = lower.strip_prefix("in ") {
        let dur = parse_duration(rest)?;
        return Ok(ParsedWhen {
            utc: now_utc + dur,
            floating_local: None,
        });
    }
    if let Some(rest) = lower.strip_prefix('+') {
        let dur = parse_duration(rest)?;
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

    // 4. Split date-part and optional time-part (`tomorrow 7:15`, `16/08/2026 15:30`, `today at 18:00`)
    let tokens: Vec<&str> = lower
        .split_whitespace()
        .filter(|t| *t != "at" && *t != "om")
        .collect();

    if tokens.is_empty() {
        return Err(CoreError::InvalidInput(format!("cannot parse time '{raw}'")));
    }

    // Single keyword
    if tokens.len() == 1 {
        let naive = match tokens[0] {
            "today" => NaiveDateTime::new(today, NaiveTime::from_hms_opt(18, 0, 0).unwrap()),
            "tonight" => NaiveDateTime::new(today, NaiveTime::from_hms_opt(20, 0, 0).unwrap()),
            "tomorrow" => NaiveDateTime::new(
                today + Duration::days(1),
                NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            ),
            "yesterday" => NaiveDateTime::new(
                today - Duration::days(1),
                NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            ),
            date_tok => {
                let date = parse_calendar_date(date_tok, today.year())
                    .ok_or_else(|| CoreError::InvalidInput(format!("cannot parse time '{raw}'")))?;
                NaiveDateTime::new(date, NaiveTime::from_hms_opt(9, 0, 0).unwrap())
            }
        };
        return Ok(ParsedWhen {
            utc: resolve_floating_local(naive, offset_secs),
            floating_local: Some(naive),
        });
    }

    // Date + time (`tomorrow 15:30`, `2026-12-06 15:30`, `16/08/2026 3pm`)
    if tokens.len() == 2 {
        let date = match tokens[0] {
            "today" => Some(today),
            "tomorrow" => Some(today + Duration::days(1)),
            "yesterday" => Some(today - Duration::days(1)),
            other => parse_calendar_date(other, today.year()),
        };

        if let (Some(d), Some(t)) = (date, parse_clock_time(tokens[1])) {
            let naive = NaiveDateTime::new(d, t);
            return Ok(ParsedWhen {
                utc: resolve_floating_local(naive, offset_secs),
                floating_local: Some(naive),
            });
        }
    }

    Err(CoreError::InvalidInput(format!(
        "cannot parse time '{raw}' (examples: 25m, 1h30m, 15:30, tomorrow 9:00, 16/08/2026)"
    )))
}

#[allow(dead_code)]
pub fn parse_when(raw: &str, now_utc: DateTime<Utc>) -> CoreResult<DateTime<Utc>> {
    let offset = now_utc.with_timezone(&Local).offset().local_minus_utc();
    Ok(parse_when_with_offset(raw, now_utc, offset)?.utc)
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
