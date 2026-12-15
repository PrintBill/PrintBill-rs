//! Text, money, weight and date formatting. The app uses Dutch number format.

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime};

pub fn money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let value = cents.abs();
    let euros = value / 100;
    let rest = value % 100;
    format!("{sign}\u{20ac} {},{:02}", thousands(euros), rest)
}

pub fn money_plain(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let value = cents.abs();
    format!("{sign}{},{:02}", thousands(value / 100), value % 100)
}

fn thousands(value: i64) -> String {
    let raw = value.to_string();
    let mut out = String::new();
    for (index, ch) in raw.chars().enumerate() {
        if index > 0 && (raw.len() - index) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

pub fn grams(value: f64) -> String {
    if value >= 1000.0 {
        format!("{} kg", number(value / 1000.0, 2))
    } else {
        format!("{} g", number(value, 1))
    }
}

pub fn number(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    text.replace('.', ",")
}

pub fn duration(seconds: i64) -> String {
    if seconds <= 0 {
        return "0 min".to_string();
    }
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 && minutes > 0 {
        format!("{hours} u {minutes} min")
    } else if hours > 0 {
        format!("{hours} u")
    } else if minutes > 0 {
        format!("{minutes} min")
    } else {
        format!("{seconds} s")
    }
}

pub fn duration_en(seconds: i64) -> String {
    if seconds <= 0 {
        return "0 min".to_string();
    }
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 && minutes > 0 {
        format!("{hours} h {minutes} min")
    } else if hours > 0 {
        format!("{hours} h")
    } else if minutes > 0 {
        format!("{minutes} min")
    } else {
        format!("{seconds} s")
    }
}

pub fn date(value: &str) -> String {
    match parse_datetime(value) {
        Some(parsed) => parsed.format("%d-%m-%Y").to_string(),
        None => "\u{2014}".to_string(),
    }
}

pub fn datetime(value: &str) -> String {
    match parse_datetime(value) {
        Some(parsed) => parsed.format("%d-%m-%Y %H:%M").to_string(),
        None => "\u{2014}".to_string(),
    }
}

pub fn parse_datetime(value: &str) -> Option<NaiveDateTime> {
    let text = value.trim();
    if text.is_empty() {
        return None;
    }
    for format in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M"] {
        if let Ok(parsed) = NaiveDateTime::parse_from_str(text, format) {
            return Some(parsed);
        }
    }
    for format in ["%Y-%m-%d", "%d-%m-%Y", "%d/%m/%Y"] {
        if let Ok(parsed) = NaiveDate::parse_from_str(text, format) {
            return parsed.and_hms_opt(0, 0, 0);
        }
    }
    None
}

pub fn now_iso() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn today_iso() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn month_key(value: NaiveDate) -> String {
    format!("{:04}-{:02}", value.year(), value.month())
}

pub fn month_label(key: &str) -> String {
    const NAMES: [&str; 12] = [
        "jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec",
    ];
    let mut parts = key.split('-');
    let year = parts.next().unwrap_or("");
    let month: usize = parts.next().and_then(|m| m.parse().ok()).unwrap_or(0);
    if month == 0 || month > 12 {
        return key.to_string();
    }
    let short_year = if year.len() >= 2 { &year[year.len() - 2..] } else { year };
    format!("{} {}", NAMES[month - 1], short_year)
}

pub fn euro_input_to_cents(value: &str) -> i64 {
    let mut text = value.trim().replace('\u{20ac}', "").replace(' ', "");
    if text.is_empty() {
        return 0;
    }
    if text.contains(',') {
        text = text.replace('.', "").replace(',', ".");
    }
    match text.parse::<f64>() {
        Ok(parsed) => (parsed * 100.0).round() as i64,
        Err(_) => 0,
    }
}

pub fn cents_to_euro_input(cents: i64) -> String {
    format!("{:.2}", cents as f64 / 100.0).replace('.', ",")
}

pub fn normalize_prefix(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(6)
        .collect::<String>()
        .to_uppercase();
    if cleaned.is_empty() {
        "PB".to_string()
    } else {
        cleaned
    }
}

pub fn slugify(value: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "afrekening".to_string()
    } else {
        trimmed
    }
}

pub fn safe_filename(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { ' ' } else { c })
        .collect();
    let squeezed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = squeezed.trim_matches(|c: char| c == '.' || c == ' ').to_string();
    if trimmed.is_empty() {
        "document".to_string()
    } else {
        trimmed.chars().take(80).collect()
    }
}

pub fn human_size(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if value < 1024.0 || unit == "GB" {
            return if unit == "B" {
                format!("{value:.0} {unit}")
            } else {
                format!("{value:.1} {unit}")
            };
        }
        value /= 1024.0;
    }
    format!("{value:.1} GB")
}
