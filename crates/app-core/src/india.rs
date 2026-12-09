use chrono::{Datelike, Duration, FixedOffset, NaiveDate, Timelike, Utc};

use crate::models::{CoreError, Recurrence};

/// Fixed IST offset (`UTC+05:30`) so "Today" resets at midnight in India.
pub const IST_OFFSET_SECONDS: i32 = 5 * 3600 + 30 * 60;

/// Returns a time-aware IST greeting ("Good morning", "Good afternoon", "Good evening").
pub fn ist_greeting() -> &'static str {
    let ist = FixedOffset::east_opt(IST_OFFSET_SECONDS).expect("valid IST offset");
    let hour = Utc::now().with_timezone(&ist).hour();
    match hour {
        4..=11 => "Good morning",
        12..=16 => "Good afternoon",
        _ => "Good evening",
    }
}

/// Returns the current date string (`YYYY-MM-DD`) in Indian Standard Time (`UTC+05:30`).
pub fn today_ist_date() -> String {
    let ist = FixedOffset::east_opt(IST_OFFSET_SECONDS).expect("valid IST offset");
    Utc::now().with_timezone(&ist).format("%Y-%m-%d").to_string()
}

/// Returns the current RFC 3339 timestamp in IST (`UTC+05:30`).
pub fn now_ist_iso() -> String {
    let ist = FixedOffset::east_opt(IST_OFFSET_SECONDS).expect("valid IST offset");
    Utc::now().with_timezone(&ist).to_rfc3339()
}

/// Returns `YYYY-MM` prefix for a given `YYYY-MM-DD` date string.
pub fn month_prefix(date_str: &str) -> &str {
    if date_str.len() >= 7 {
        &date_str[..7]
    } else {
        date_str
    }
}

/// Adds days to an ISO `YYYY-MM-DD` date string, returning `None` if invalid.
pub fn add_days_iso(date_str: &str, days: i64) -> Option<String> {
    let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").ok()?;
    Some((date + Duration::days(days)).format("%Y-%m-%d").to_string())
}

/// Computes the next due date for a recurring task when completed.
pub fn next_recurrence_date(current_due: Option<&str>, recurrence: Recurrence, fallback_today: &str) -> Option<String> {
    if recurrence == Recurrence::None {
        return None;
    }
    let base_str = current_due
        .filter(|d| !d.is_empty())
        .unwrap_or(fallback_today);
    let base = NaiveDate::parse_from_str(base_str, "%Y-%m-%d").ok()?;
    let next = match recurrence {
        Recurrence::None => return None,
        Recurrence::Daily => base + Duration::days(1),
        Recurrence::Weekly => base + Duration::days(7),
        Recurrence::Monthly => add_one_month(base),
    };
    Some(next.format("%Y-%m-%d").to_string())
}

fn add_one_month(date: NaiveDate) -> NaiveDate {
    let (year, month) = if date.month() == 12 {
        (date.year() + 1, 1)
    } else {
        (date.year(), date.month() + 1)
    };
    // Clamp day to end of target month (e.g., Jan 31 -> Feb 28/29)
    let mut day = date.day();
    while day > 1 {
        if let Some(d) = NaiveDate::from_ymd_opt(year, month, day) {
            return d;
        }
        day -= 1;
    }
    NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(date)
}

/// Formats integer paise using the Indian numbering system (`₹1,25,000.00`).
pub fn format_inr_paise(amount_paise: i64, symbol: &str) -> String {
    let negative = amount_paise < 0;
    let abs = amount_paise.unsigned_abs();
    let rupees = abs / 100;
    let paise = abs % 100;

    let formatted_int = format_indian_integer(rupees);
    let sign = if negative { "-" } else { "" };
    format!("{sign}{symbol}{formatted_int}.{paise:02}")
}

/// Formats a non-negative integer using Indian `3,2,2` grouping (lakhs/crores).
pub fn format_indian_integer(value: u64) -> String {
    let s = value.to_string();
    if s.len() <= 3 {
        return s;
    }
    let split_idx = s.len() - 3;
    let (prefix, last_three) = s.split_at(split_idx);
    let mut groups = Vec::new();
    let mut rest = prefix;
    while rest.len() > 2 {
        let idx = rest.len() - 2;
        let (head, tail) = rest.split_at(idx);
        groups.push(tail);
        rest = head;
    }
    if !rest.is_empty() {
        groups.push(rest);
    }
    groups.reverse();
    format!("{},{}", groups.join(","), last_three)
}

/// Parses a decimal currency string (e.g., `"1,250.50"` or `"450"`) into exact integer paise.
pub fn parse_amount_to_paise(raw: &str) -> Result<i64, CoreError> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| *c != ',' && *c != '₹' && *c != '$' && !c.is_whitespace())
        .collect();

    if cleaned.is_empty() {
        return Err(CoreError::Validation("Amount cannot be empty.".into()));
    }
    if cleaned.starts_with('-') {
        return Err(CoreError::Validation("Amount must be positive.".into()));
    }

    let parts: Vec<&str> = cleaned.split('.').collect();
    if parts.len() > 2 {
        return Err(CoreError::Validation("Invalid decimal amount.".into()));
    }

    let whole_str = if parts[0].is_empty() { "0" } else { parts[0] };
    let whole: i64 = whole_str
        .parse()
        .map_err(|_| CoreError::Validation("Amount must contain valid digits.".into()))?;

    let frac: i64 = if parts.len() == 2 {
        let frac_str = parts[1];
        if frac_str.len() > 2 || !frac_str.chars().all(|c| c.is_ascii_digit()) {
            return Err(CoreError::Validation(
                "Amount supports at most 2 decimal places.".into(),
            ));
        }
        match frac_str.len() {
            0 => 0,
            1 => frac_str.parse::<i64>().unwrap_or(0) * 10,
            2 => frac_str.parse::<i64>().unwrap_or(0),
            _ => unreachable!(),
        }
    } else {
        0
    };

    whole
        .checked_mul(100)
        .and_then(|v| v.checked_add(frac))
        .filter(|v| *v > 0)
        .ok_or_else(|| CoreError::Validation("Amount is out of range or zero.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_indian_numbering_properly() {
        assert_eq!(format_inr_paise(500, "₹"), "₹5.00");
        assert_eq!(format_inr_paise(125_000_00, "₹"), "₹1,25,000.00");
        assert_eq!(format_inr_paise(1_00_00_000_50, "₹"), "₹1,00,00,000.50");
        assert_eq!(format_inr_paise(-45_000_25, "₹"), "-₹45,000.25");
    }

    #[test]
    fn parses_amounts_without_float_drift() {
        assert_eq!(parse_amount_to_paise("1,250.5").unwrap(), 125_050);
        assert_eq!(parse_amount_to_paise("₹ 499.99").unwrap(), 49_999);
        assert_eq!(parse_amount_to_paise("100").unwrap(), 10_000);
        assert!(parse_amount_to_paise("0").is_err());
        assert!(parse_amount_to_paise("12.345").is_err());
        assert!(parse_amount_to_paise("-10").is_err());
    }

    #[test]
    fn calculates_monthly_recurrence_clamping_month_end() {
        assert_eq!(
            next_recurrence_date(Some("2026-01-31"), Recurrence::Monthly, "2026-01-31"),
            Some("2026-02-28".to_string())
        );
        assert_eq!(
            next_recurrence_date(Some("2026-12-09"), Recurrence::Weekly, "2026-12-09"),
            Some("2026-12-16".to_string())
        );
    }
}
