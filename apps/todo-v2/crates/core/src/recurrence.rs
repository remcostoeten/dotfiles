use crate::error::{CoreError, CoreResult};
use crate::time_parse;
use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, NaiveDateTime, Utc, Weekday};

/// First-class recurrence rule supporting both wall-clock floating local schedules
/// (that stay at the same local clock time across DST/travel) and exact UTC intervals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recurrence {
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    EveryDays(i64),
    EveryDuration(Duration),
}

impl Recurrence {
    pub fn parse(raw: &str) -> CoreResult<Self> {
        let norm = raw.trim().to_ascii_lowercase();
        if norm.is_empty() {
            return Err(CoreError::InvalidInput("recurrence rule cannot be empty".into()));
        }

        match norm.as_str() {
            "daily" | "day" | "every day" | "dagelijks" | "elke dag" => return Ok(Self::Daily),
            "weekdays" | "weekday" | "workdays" | "werkdagen" | "mon-fri" => {
                return Ok(Self::Weekdays);
            }
            "weekly" | "week" | "every week" | "wekelijks" | "elke week" => {
                return Ok(Self::Weekly);
            }
            "monthly" | "month" | "every month" | "maandelijks" | "elke maand" => {
                return Ok(Self::Monthly);
            }
            _ => {}
        }

        let rest = norm
            .strip_prefix("every ")
            .or_else(|| norm.strip_prefix("elke "))
            .unwrap_or(&norm);

        // `every 3 days` / `every 2 weeks` / `every 3d` / `every 2h`
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        if tokens.len() == 2
            && let Ok(n) = tokens[0].parse::<i64>()
            && n > 0
        {
            return match tokens[1] {
                "d" | "day" | "days" | "dag" | "dagen" => Ok(Self::EveryDays(n)),
                "w" | "wk" | "week" | "weeks" | "weken" => Ok(Self::EveryDays(n * 7)),
                "h" | "hr" | "hrs" | "hour" | "hours" | "uur" => {
                    Ok(Self::EveryDuration(Duration::hours(n)))
                }
                "m" | "min" | "mins" | "minute" | "minutes" | "minuut" | "minuten" => {
                    Ok(Self::EveryDuration(Duration::minutes(n)))
                }
                "s" | "sec" | "secs" | "second" | "seconds" => {
                    Ok(Self::EveryDuration(Duration::seconds(n)))
                }
                _ => Err(CoreError::InvalidInput(format!(
                    "unknown recurrence '{raw}' (examples: daily, weekdays, weekly, monthly, every 2d, every 4h)"
                ))),
            };
        }

        // Compact shorthand like `every 3d`, `every 2w`, `every 4h`, `2d`
        if let Some(days_str) = rest.strip_suffix('d')
            && let Ok(n) = days_str.trim().parse::<i64>()
            && n > 0
        {
            return Ok(Self::EveryDays(n));
        }
        if let Some(weeks_str) = rest.strip_suffix('w')
            && let Ok(n) = weeks_str.trim().parse::<i64>()
            && n > 0
        {
            return Ok(Self::EveryDays(n * 7));
        }

        let dur = time_parse::parse_duration(rest).map_err(|_| {
            CoreError::InvalidInput(format!(
                "unknown recurrence '{raw}' (examples: daily, weekdays, weekly, monthly, every 2d, every 4h)"
            ))
        })?;
        Ok(Self::EveryDuration(dur))
    }

    /// Canonical normalized string persisted in SQLite.
    pub fn canonical(&self) -> String {
        match self {
            Self::Daily => "daily".into(),
            Self::Weekdays => "weekdays".into(),
            Self::Weekly => "weekly".into(),
            Self::Monthly => "monthly".into(),
            Self::EveryDays(1) => "daily".into(),
            Self::EveryDays(7) => "weekly".into(),
            Self::EveryDays(d) => format!("every {d}d"),
            Self::EveryDuration(dur) => {
                let secs = dur.num_seconds();
                if secs % 3600 == 0 {
                    format!("every {}h", secs / 3600)
                } else if secs % 60 == 0 {
                    format!("every {}m", secs / 60)
                } else {
                    format!("every {secs}s")
                }
            }
        }
    }

    /// Computes the next occurrence strictly after `after_utc`, starting from the previous
    /// scheduled instant (or `after_utc` if none).
    ///
    /// Calendar rules (`Daily`, `Weekdays`, `Weekly`, `Monthly`, `EveryDays`) advance in
    /// floating local wall-clock time so `09:00` stays `09:00` across DST/timezone changes.
    /// Sub-day intervals (`EveryDuration`) advance in exact UTC seconds.
    pub fn next_after(
        &self,
        prev_utc: DateTime<Utc>,
        prev_floating: Option<NaiveDateTime>,
        after_utc: DateTime<Utc>,
        offset_secs: i32,
    ) -> (DateTime<Utc>, Option<NaiveDateTime>) {
        match self {
            Self::EveryDuration(dur) => {
                let mut next = prev_utc + *dur;
                while next <= after_utc {
                    next += *dur;
                }
                (next, None)
            }
            calendar_rule => {
                let offset = FixedOffset::east_opt(offset_secs)
                    .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
                let mut naive =
                    prev_floating.unwrap_or_else(|| prev_utc.with_timezone(&offset).naive_local());

                loop {
                    naive = step_naive_calendar(calendar_rule, naive);
                    let utc = time_parse::resolve_floating_local(naive, offset_secs);
                    if utc > after_utc {
                        return (utc, Some(naive));
                    }
                }
            }
        }
    }
}

fn step_naive_calendar(rule: &Recurrence, dt: NaiveDateTime) -> NaiveDateTime {
    match rule {
        Recurrence::Daily => dt + Duration::days(1),
        Recurrence::Weekdays => {
            let mut d = dt.date() + Duration::days(1);
            while matches!(d.weekday(), Weekday::Sat | Weekday::Sun) {
                d += Duration::days(1);
            }
            NaiveDateTime::new(d, dt.time())
        }
        Recurrence::Weekly => dt + Duration::days(7),
        Recurrence::Monthly => {
            let d = add_one_month(dt.date());
            NaiveDateTime::new(d, dt.time())
        }
        Recurrence::EveryDays(n) => dt + Duration::days(*n),
        Recurrence::EveryDuration(_) => dt,
    }
}

fn add_one_month(date: NaiveDate) -> NaiveDate {
    let (year, month) = if date.month() == 12 {
        (date.year() + 1, 1)
    } else {
        (date.year(), date.month() + 1)
    };
    let max_day = days_in_month(year, month);
    NaiveDate::from_ymd_opt(year, month, date.day().min(max_day))
        .unwrap_or_else(|| date + Duration::days(30))
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next.and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(28)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_calendar_and_interval_recurrence_rules() {
        assert_eq!(Recurrence::parse("daily").unwrap(), Recurrence::Daily);
        assert_eq!(Recurrence::parse("weekdays").unwrap(), Recurrence::Weekdays);
        assert_eq!(Recurrence::parse("weekly").unwrap(), Recurrence::Weekly);
        assert_eq!(Recurrence::parse("monthly").unwrap(), Recurrence::Monthly);
        assert_eq!(Recurrence::parse("every 3 days").unwrap(), Recurrence::EveryDays(3));
        assert_eq!(
            Recurrence::parse("every 4h").unwrap(),
            Recurrence::EveryDuration(Duration::hours(4))
        );
        assert!(Recurrence::parse("nonsense").is_err());
    }

    #[test]
    fn weekdays_skips_weekend_and_keeps_floating_clock_across_dst() {
        // Friday 2026-03-27 09:00 CET (+01:00) == 08:00Z
        let fri_naive = NaiveDate::from_ymd_opt(2026, 3, 27)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap();
        let fri_utc = time_parse::resolve_floating_local(fri_naive, 3600);

        // Next weekday is Monday 2026-03-30, after spring-forward DST to CEST (+02:00).
        let (next_utc, next_floating) =
            Recurrence::Weekdays.next_after(fri_utc, Some(fri_naive), fri_utc, 7200);
        assert_eq!(
            next_floating,
            Some(
                NaiveDate::from_ymd_opt(2026, 3, 30)
                    .unwrap()
                    .and_hms_opt(9, 0, 0)
                    .unwrap()
            )
        );
        // 09:00 CEST (+02:00) == 07:00Z
        assert_eq!(
            next_utc,
            DateTime::parse_from_rfc3339("2026-03-30T07:00:00Z")
                .unwrap()
                .with_timezone(&Utc)
        );
    }
}
