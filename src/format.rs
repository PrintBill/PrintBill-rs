//! Text, money, weight and date formatting, driven by the selected language
//! and currency. Amounts stay stored as whole cents in the database. Changing
//! the currency only changes how those cents are shown; it never converts or
//! rewrites stored values.

use std::cell::RefCell;

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime};

use crate::i18n::Lang;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Currency {
    Eur,
    Usd,
    Gbp,
    Chf,
    Cad,
}

impl Currency {
    pub const ALL: [Currency; 5] = [Currency::Eur, Currency::Usd, Currency::Gbp, Currency::Chf, Currency::Cad];

    pub fn code(self) -> &'static str {
        match self {
            Currency::Eur => "EUR",
            Currency::Usd => "USD",
            Currency::Gbp => "GBP",
            Currency::Chf => "CHF",
            Currency::Cad => "CAD",
        }
    }

    pub fn from_code(code: &str) -> Currency {
        match code.trim().to_uppercase().as_str() {
            "USD" => Currency::Usd,
            "GBP" => Currency::Gbp,
            "CHF" => Currency::Chf,
            "CAD" => Currency::Cad,
            _ => Currency::Eur,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Currency::Eur => "€",
            Currency::Usd => "$",
            Currency::Gbp => "£",
            Currency::Chf => "CHF",
            Currency::Cad => "C$",
        }
    }

    /// Name in the interface language.
    pub fn name(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Currency::Eur, Lang::Nl) => "EUR – Euro",
            (Currency::Eur, Lang::En) => "EUR – Euro",
            (Currency::Eur, Lang::Fr) => "EUR – Euro",
            (Currency::Eur, Lang::De) => "EUR – Euro",
            (Currency::Eur, Lang::Es) => "EUR – Euro",
            (Currency::Usd, Lang::Nl) => "USD – Amerikaanse dollar",
            (Currency::Usd, Lang::En) => "USD – US dollar",
            (Currency::Usd, Lang::Fr) => "USD – Dollar américain",
            (Currency::Usd, Lang::De) => "USD – US-Dollar",
            (Currency::Usd, Lang::Es) => "USD – Dólar estadounidense",
            (Currency::Gbp, Lang::Nl) => "GBP – Britse pond",
            (Currency::Gbp, Lang::En) => "GBP – British pound",
            (Currency::Gbp, Lang::Fr) => "GBP – Livre sterling",
            (Currency::Gbp, Lang::De) => "GBP – Britisches Pfund",
            (Currency::Gbp, Lang::Es) => "GBP – Libra esterlina",
            (Currency::Chf, Lang::Nl) => "CHF – Zwitserse frank",
            (Currency::Chf, Lang::En) => "CHF – Swiss franc",
            (Currency::Chf, Lang::Fr) => "CHF – Franc suisse",
            (Currency::Chf, Lang::De) => "CHF – Schweizer Franken",
            (Currency::Chf, Lang::Es) => "CHF – Franco suizo",
            (Currency::Cad, Lang::Nl) => "CAD – Canadese dollar",
            (Currency::Cad, Lang::En) => "CAD – Canadian dollar",
            (Currency::Cad, Lang::Fr) => "CAD – Dollar canadien",
            (Currency::Cad, Lang::De) => "CAD – Kanadischer Dollar",
            (Currency::Cad, Lang::Es) => "CAD – Dólar canadiense",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FormatContext {
    pub lang: Lang,
    pub currency: Currency,
}

thread_local! {
    static CONTEXT: RefCell<FormatContext> = const { RefCell::new(FormatContext { lang: Lang::Nl, currency: Currency::Eur }) };
}

pub fn set_context(lang: Lang, currency: Currency) {
    CONTEXT.with(|ctx| {
        *ctx.borrow_mut() = FormatContext { lang, currency };
    });
}

pub fn context() -> FormatContext {
    CONTEXT.with(|ctx| *ctx.borrow())
}

pub fn current_currency() -> Currency {
    context().currency
}

/// Format whole cents in the active language and currency.
pub fn money(cents: i64) -> String {
    let ctx = context();
    format_money(cents, ctx.lang, ctx.currency)
}

pub fn format_money(cents: i64, lang: Lang, currency: Currency) -> String {
    let negative = cents < 0;
    let value = cents.abs();
    let whole = value / 100;
    let fract = value % 100;
    let sign = if negative { "-" } else { "" };
    let number = format!("{}{}{}{:02}", sign, grouped(whole, lang), decimal_sep(lang), fract);
    let prefix = matches!(lang, Lang::En)
        || matches!((currency, lang), (Currency::Usd, Lang::Nl | Lang::En | Lang::De) | (Currency::Gbp, Lang::Nl | Lang::En) | (Currency::Chf, Lang::Nl) | (Currency::Cad, Lang::Nl | Lang::En));
    let symbol = match (currency, lang) {
        (Currency::Usd, Lang::Nl) => "US$",
        (Currency::Usd, Lang::Fr) => "$US",
        (Currency::Usd, Lang::De) => "$",
        (Currency::Usd, Lang::Es) => "US$",
        (Currency::Usd, Lang::En) => "$",
        (Currency::Gbp, _) => "£",
        (Currency::Chf, _) => "CHF",
        (Currency::Cad, Lang::En) => "CA$",
        (Currency::Cad, Lang::Fr) => "$ CA",
        (Currency::Cad, Lang::De | Lang::Es) => "CAD",
        (Currency::Cad, Lang::Nl) => "C$",
        (Currency::Eur, _) => "€",
    };
    if prefix {
        if lang == Lang::En && currency != Currency::Eur {
            format!("{symbol}{number}")
        } else if matches!(currency, Currency::Eur) && lang == Lang::En {
            format!("{symbol}{number}")
        } else {
            format!("{symbol} {number}")
        }
    } else {
        format!("{number} {symbol}")
    }
}

fn decimal_sep(lang: Lang) -> &'static str {
    match lang {
        Lang::En => ".",
        _ => ",",
    }
}

fn group_sep(lang: Lang) -> &'static str {
    match lang {
        Lang::En => ",",
        Lang::Fr => "\u{202f}",
        _ => ".",
    }
}

fn grouped(value: i64, lang: Lang) -> String {
    let raw = value.to_string();
    let mut out = String::new();
    for (index, ch) in raw.chars().enumerate() {
        if index > 0 && (raw.len() - index) % 3 == 0 {
            out.push_str(group_sep(lang));
        }
        out.push(ch);
    }
    out
}

pub fn money_plain(cents: i64) -> String {
    let ctx = context();
    let sign = if cents < 0 { "-" } else { "" };
    let value = cents.abs();
    format!(
        "{sign}{}{}{:02}",
        grouped(value / 100, ctx.lang),
        decimal_sep(ctx.lang),
        value % 100
    )
}

pub fn grams(value: f64) -> String {
    let lang = context().lang;
    if value >= 1000.0 {
        format!("{} kg", number(value / 1000.0, 2))
    } else {
        let _ = lang;
        format!("{} g", number(value, 1))
    }
}

pub fn number(value: f64, decimals: usize) -> String {
    let lang = context().lang;
    let text = format!("{value:.decimals$}");
    let negative = text.starts_with('-') && text.contains(|c: char| matches!(c, '1'..='9'));
    let body = text.trim_start_matches('-');
    let (whole, fract) = body.split_once('.').unwrap_or((body, ""));
    let mut whole_out = String::new();
    for (index, ch) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            whole_out.push_str(group_sep(lang));
        }
        whole_out.push(ch);
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&whole_out);
    if !fract.is_empty() {
        out.push_str(decimal_sep(lang));
        out.push_str(fract);
    }
    out
}

pub fn duration(seconds: i64) -> String {
    duration_for(seconds, context().lang)
}

pub fn duration_for(seconds: i64, lang: Lang) -> String {
    if seconds <= 0 {
        return "0 min".to_string();
    }
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let (h, m, s) = match lang {
        Lang::Nl => ("u", "min", "s"),
        Lang::En => ("h", "min", "s"),
        Lang::Fr => ("h", "min", "s"),
        Lang::De => ("Std.", "Min.", "Sek."),
        Lang::Es => ("h", "min", "s"),
    };
    if hours > 0 && minutes > 0 {
        format!("{hours} {h} {minutes} {m}")
    } else if hours > 0 {
        format!("{hours} {h}")
    } else if minutes > 0 {
        format!("{minutes} {m}")
    } else {
        format!("{seconds} {s}")
    }
}

/// Kept for older call sites. The active language now decides the format.
pub fn duration_en(seconds: i64) -> String {
    duration_for(seconds, Lang::En)
}

pub fn date(value: &str) -> String {
    match parse_datetime(value) {
        Some(parsed) => format_date(parsed.date(), context().lang),
        None => "\u{2014}".to_string(),
    }
}

pub fn format_date(date: NaiveDate, lang: Lang) -> String {
    let pattern = match lang {
        Lang::Nl => "%d-%m-%Y",
        Lang::En => "%m/%d/%Y",
        Lang::Fr | Lang::Es => "%d/%m/%Y",
        Lang::De => "%d.%m.%Y",
    };
    date.format(pattern).to_string()
}

pub fn datetime(value: &str) -> String {
    match parse_datetime(value) {
        Some(parsed) => format!(
            "{} {}",
            format_date(parsed.date(), context().lang),
            parsed.format("%H:%M")
        ),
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
    for format in ["%Y-%m-%d", "%d-%m-%Y", "%d/%m/%Y", "%d.%m.%Y", "%m/%d/%Y"] {
        if let Ok(parsed) = NaiveDate::parse_from_str(text, format) {
            return parsed.and_hms_opt(0, 0, 0);
        }
    }
    None
}

pub fn parse_date(value: &str) -> Option<NaiveDate> {
    parse_datetime(value).map(|dt| dt.date())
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
    month_label_for(key, context().lang)
}

pub fn month_label_for(key: &str, lang: Lang) -> String {
    let nl = ["jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec"];
    let en = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let fr = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    let de = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];
    let es = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"];
    let names = match lang {
        Lang::Nl => &nl,
        Lang::En => &en,
        Lang::Fr => &fr,
        Lang::De => &de,
        Lang::Es => &es,
    };
    let mut parts = key.split('-');
    let year = parts.next().unwrap_or("");
    let month: usize = parts.next().and_then(|m| m.parse().ok()).unwrap_or(0);
    if month == 0 || month > 12 {
        return key.to_string();
    }
    let short_year = if year.len() >= 2 { &year[year.len() - 2..] } else { year };
    format!("{} {}", names[month - 1], short_year)
}

pub fn month_name(month: u32, lang: Lang) -> &'static str {
    let nl = ["januari", "februari", "maart", "april", "mei", "juni", "juli", "augustus", "september", "oktober", "november", "december"];
    let en = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let fr = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    let de = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
    let es = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
    let names = match lang {
        Lang::Nl => &nl,
        Lang::En => &en,
        Lang::Fr => &fr,
        Lang::De => &de,
        Lang::Es => &es,
    };
    names[(month.clamp(1, 12) - 1) as usize]
}

/// Written out date, such as `28 december 2026`.
pub fn date_long(value: &str, lang: Lang) -> String {
    use chrono::Datelike;
    let Some(date) = parse_date(value) else { return "\u{2014}".to_string() };
    let (day, month, year) = (date.day(), month_name(date.month(), lang), date.year());
    match lang {
        Lang::Nl | Lang::Fr => format!("{day} {month} {year}"),
        Lang::En => format!("{month} {day}, {year}"),
        Lang::De => format!("{day}. {month} {year}"),
        Lang::Es => format!("{day} de {month} de {year}"),
    }
}

/// Parse a typed amount. Accepts both comma and dot decimals, including
/// thousands separators such as `1.234,56` and `1,234.56`.
pub fn money_input_to_cents(value: &str) -> i64 {
    parse_amount(value).map(|v| (v * 100.0).round() as i64).unwrap_or(0)
}

pub fn parse_amount(value: &str) -> Option<f64> {
    let mut text: String = value
        .trim()
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-')
        .collect();
    if text.is_empty() {
        return None;
    }
    let last_dot = text.rfind('.');
    let last_comma = text.rfind(',');
    match (last_dot, last_comma) {
        (Some(d), Some(c)) => {
            let thou = if d > c { ',' } else { '.' };
            text = text.replace(thou, "");
            let decimal = if d > c { '.' } else { ',' };
            let mut parts: Vec<String> = text.split(decimal).map(|s| s.to_string()).collect();
            if parts.len() >= 2 {
                let frac = parts.pop().unwrap_or_default();
                let int = parts.join("");
                text = format!("{int}.{frac}");
            }
        }
        (Some(_), None) => {
            // A single dot is a decimal dot; multiple dots are thousands.
            if text.matches('.').count() > 1 {
                text = text.replace('.', "");
            }
        }
        (None, Some(_)) => {
            if text.matches(',').count() > 1 {
                text = text.replace(',', "");
            } else {
                text = text.replace(',', ".");
            }
        }
        _ => {}
    }
    text.parse::<f64>().ok()
}

pub fn euro_input_to_cents(value: &str) -> i64 {
    money_input_to_cents(value)
}

pub fn cents_to_euro_input(cents: i64) -> String {
    let ctx = context();
    format!("{:.2}", cents as f64 / 100.0).replace('.', decimal_sep(ctx.lang))
}

pub fn cents_to_input(cents: i64) -> String {
    format!("{:.2}", cents as f64 / 100.0)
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

/// Parse `#RRGGBB` (or `RRGGBB`) into an RGB triple.
pub fn parse_hex_rgb(value: &str) -> Option<(u8, u8, u8)> {
    let raw = value.trim().trim_start_matches('#');
    if raw.len() != 6 || !raw.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
    let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
    let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
    Some((r, g, b))
}

/// Human-readable colour name for a filament colour, in the active language.
/// The swatch stays the primary visual; this label avoids showing raw hex codes.
pub fn color_label(hex: &str, lang: Lang) -> String {
    let Some((r, g, b)) = parse_hex_rgb(hex) else {
        return "\u{2014}".to_string();
    };
    const NAMES: [([i32; 3], [&str; 5]); 13] = [
        ([0, 0, 0], ["Zwart", "Black", "Noir", "Schwarz", "Negro"]),
        ([255, 255, 255], ["Wit", "White", "Blanc", "Weiß", "Blanco"]),
        ([128, 128, 128], ["Grijs", "Grey", "Gris", "Grau", "Gris"]),
        ([220, 30, 30], ["Rood", "Red", "Rouge", "Rot", "Rojo"]),
        ([245, 130, 20], ["Oranje", "Orange", "Orange", "Orange", "Naranja"]),
        ([245, 215, 20], ["Geel", "Yellow", "Jaune", "Gelb", "Amarillo"]),
        ([30, 160, 70], ["Groen", "Green", "Vert", "Grün", "Verde"]),
        ([20, 170, 170], ["Turkoois", "Turquoise", "Turquoise", "Türkis", "Turquesa"]),
        ([25, 90, 210], ["Blauw", "Blue", "Bleu", "Blau", "Azul"]),
        ([130, 50, 190], ["Paars", "Purple", "Violet", "Violett", "Morado"]),
        ([245, 130, 175], ["Roze", "Pink", "Rose", "Rosa", "Rosa"]),
        ([140, 90, 50], ["Bruin", "Brown", "Marron", "Braun", "Marrón"]),
        ([200, 165, 60], ["Goud", "Gold", "Or", "Gold", "Dorado"]),
    ];
    let (pr, pg, pb) = (r as i32, g as i32, b as i32);
    let mut best = 0usize;
    let mut best_dist = i32::MAX;
    for (index, (rgb, _)) in NAMES.iter().enumerate() {
        let dr = pr - rgb[0];
        let dg = pg - rgb[1];
        let db = pb - rgb[2];
        let dist = dr * dr + dg * dg + db * db;
        if dist < best_dist {
            best_dist = dist;
            best = index;
        }
    }
    let lang_index = match lang {
        Lang::Nl => 0,
        Lang::En => 1,
        Lang::Fr => 2,
        Lang::De => 3,
        Lang::Es => 4,
    };
    NAMES[best].1[lang_index].to_string()
}

/// Supported units for quote and order lines. Stored as stable codes.
pub const UNITS: [&str; 8] = ["piece", "g", "kg", "ml", "l", "m", "cm", "hour"];

pub fn normalize_unit(unit: &str) -> &'static str {
    let code = unit.trim().to_lowercase();
    UNITS
        .iter()
        .find(|candidate| **candidate == code.as_str())
        .copied()
        .unwrap_or("piece")
}

/// Full unit name for dropdowns and labels.
pub fn unit_label(unit: &str, lang: Lang) -> &'static str {
    match (normalize_unit(unit), lang) {
        ("piece", Lang::Nl) => "Stuk",
        ("piece", Lang::En) => "Piece",
        ("piece", Lang::Fr) => "Pièce",
        ("piece", Lang::De) => "Stück",
        ("piece", Lang::Es) => "Unidad",
        ("g", Lang::Nl | Lang::En | Lang::De) => "Gram",
        ("g", Lang::Fr) => "Gramme",
        ("g", Lang::Es) => "Gramo",
        ("kg", Lang::Nl | Lang::En) => "Kilogram",
        ("kg", Lang::Fr) => "Kilogramme",
        ("kg", Lang::De) => "Kilogramm",
        ("kg", Lang::Es) => "Kilogramo",
        ("ml", Lang::Nl | Lang::En | Lang::De) => "Milliliter",
        ("ml", Lang::Fr) => "Millilitre",
        ("ml", Lang::Es) => "Mililitro",
        ("l", Lang::Nl | Lang::De) => "Liter",
        ("l", Lang::En) => "Litre",
        ("l", Lang::Fr) => "Litre",
        ("l", Lang::Es) => "Litro",
        ("m", _) => "Meter",
        ("cm", Lang::Nl) => "Centimeter",
        ("cm", Lang::En) => "Centimetre",
        ("cm", Lang::Fr) => "Centimètre",
        ("cm", Lang::De) => "Zentimeter",
        ("cm", Lang::Es) => "Centímetro",
        ("hour", Lang::Nl) => "Uur",
        ("hour", Lang::En) => "Hour",
        ("hour", Lang::Fr) => "Heure",
        ("hour", Lang::De) => "Stunde",
        ("hour", Lang::Es) => "Hora",
        _ => "Stuk",
    }
}

fn unit_symbol(unit: &str) -> &'static str {
    match normalize_unit(unit) {
        "g" => "g",
        "kg" => "kg",
        "ml" => "ml",
        "l" => "l",
        "m" => "m",
        "cm" => "cm",
        _ => "",
    }
}

/// Quantity with its unit, e.g. `120 g`, `15 ml`, `1 stuk`, `3 uur`.
/// Uses the singular form for one and the plural form for more.
pub fn quantity_with_unit(quantity: i64, unit: &str, lang: Lang) -> String {
    let qty = quantity.max(1);
    let code = normalize_unit(unit);
    match code {
        "piece" | "hour" => {
            let (one, many) = match (code, lang) {
                ("piece", Lang::Nl) => ("stuk", "stuks"),
                ("piece", Lang::En) => ("piece", "pieces"),
                ("piece", Lang::Fr) => ("pièce", "pièces"),
                ("piece", Lang::De) => ("Stück", "Stück"),
                ("piece", Lang::Es) => ("unidad", "unidades"),
                ("hour", Lang::Nl) => ("uur", "uur"),
                ("hour", Lang::En) => ("hour", "hours"),
                ("hour", Lang::Fr) => ("heure", "heures"),
                ("hour", Lang::De) => ("Stunde", "Stunden"),
                ("hour", Lang::Es) => ("hora", "horas"),
                _ => ("", ""),
            };
            format!("{} {}", qty, if qty == 1 { one } else { many })
        }
        _ => format!("{} {}", qty, unit_symbol(code)),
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
