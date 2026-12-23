//! Central translations for the five PrintBill languages.
//!
//! Existing screens call `lang.pick(nl, en)`. That keeps Dutch and English next
//! to the code. French, German and Spanish come from the central table below,
//! keyed by the English text. New screens can call `lang.tr("English text")` so
//! every language, including Dutch, comes from one place.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Nl,
    Fr,
    De,
    Es,
}

impl Lang {
    pub const ALL: [Lang; 5] = [Lang::Nl, Lang::En, Lang::Fr, Lang::De, Lang::Es];

    pub fn pick(&self, nl: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Nl => nl,
            Lang::En => en,
            Lang::Fr => translate(en, "fr").unwrap_or(en),
            Lang::De => translate(en, "de").unwrap_or(en),
            Lang::Es => translate(en, "es").unwrap_or(en),
        }
    }

    /// Translate an English key into the active language. English is the key.
    pub fn tr(&self, en: &'static str) -> &'static str {
        match self {
            Lang::En => en,
            Lang::Nl => translate(en, "nl").unwrap_or(en),
            Lang::Fr => translate(en, "fr").unwrap_or(en),
            Lang::De => translate(en, "de").unwrap_or(en),
            Lang::Es => translate(en, "es").unwrap_or(en),
        }
    }

    /// Owned variant for formatted messages.
    pub fn tr_owned(&self, en: &'static str) -> String {
        self.tr(en).to_string()
    }

    pub fn code(&self) -> &'static str {
        match self {
            Lang::Nl => "nl",
            Lang::En => "en",
            Lang::Fr => "fr",
            Lang::De => "de",
            Lang::Es => "es",
        }
    }

    pub fn from_code(code: &str) -> Lang {
        let code = code.trim().to_lowercase();
        if code.starts_with("nl") {
            Lang::Nl
        } else if code.starts_with("fr") {
            Lang::Fr
        } else if code.starts_with("de") {
            Lang::De
        } else if code.starts_with("es") {
            Lang::Es
        } else {
            Lang::En
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Lang::Nl => "Nederlands",
            Lang::En => "English",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
            Lang::Es => "Español",
        }
    }

    pub fn native_name(&self) -> &'static str {
        self.name()
    }

    pub fn is_rtl(&self) -> bool {
        false
    }
}

/// Localised print status label.
pub fn status_text(lang: Lang, status: &str) -> &'static str {
    match status {
        "new" => lang.pick("Nieuw", "New"),
        "unpaid" => lang.pick("Nog niet afgerekend", "Unpaid"),
        "selected" => lang.pick("Geselecteerd", "Selected"),
        "paid" => lang.pick("Afgerond", "Settled"),
        _ => lang.pick("Onbekend", "Unknown"),
    }
}

fn translate(en: &str, lang: &str) -> Option<&'static str> {
    let table = translation_table();
    for (key, nl, fr, de, es) in table {
        if *key == en {
            return Some(match lang {
                "nl" => *nl,
                "fr" => *fr,
                "de" => *de,
                "es" => *es,
                _ => *key,
            });
        }
    }
    None
}

/// Returns the migration table: English key, Dutch, French, German, Spanish.
/// Texts that are already passed as a Dutch/English pair use the English text
/// as the key. A missing entry falls back to English, so no screen can panic.
pub fn translation_table() -> &'static [(&'static str, &'static str, &'static str, &'static str, &'static str)] {
    include!("translations.rs")
}

/// Translate error text that comes from the database or calculation layer.
/// Unknown errors pass through unchanged rather than disappearing.
pub fn error_text(message: &str, lang: Lang) -> String {
    if lang == Lang::En {
        return message.to_string();
    }
    let table = error_table();
    for (key, nl, fr, de, es) in table {
        if *key == message {
            return match lang {
                Lang::Nl => *nl,
                Lang::En => *key,
                Lang::Fr => *fr,
                Lang::De => *de,
                Lang::Es => *es,
            }
            .to_string();
        }
        if let Some(prefix) = key.strip_suffix('\u{2026}') {
            if !prefix.is_empty() && message.starts_with(prefix) {
                let translated = match lang {
                    Lang::Nl => *nl,
                    Lang::En => *key,
                    Lang::Fr => *fr,
                    Lang::De => *de,
                    Lang::Es => *es,
                };
                let translated_prefix = translated.strip_suffix('\u{2026}').unwrap_or(translated);
                return format!("{}{}", translated_prefix, &message[prefix.len()..]);
            }
        }
    }
    message.to_string()
}

pub fn error_table() -> &'static [(&'static str, &'static str, &'static str, &'static str, &'static str)] {
    include!("error_translations.rs")
}
