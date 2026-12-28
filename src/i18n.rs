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
    let english = DUTCH_ERRORS.iter().map(|(nl, en)| (*nl, *en));
    let table = error_table().iter().map(|(key, nl, fr, de, es)| {
        (*key, match lang {
            Lang::Nl => *nl,
            Lang::En => *key,
            Lang::Fr => *fr,
            Lang::De => *de,
            Lang::Es => *es,
        })
    });
    for (key, text) in english.filter(|_| lang == Lang::En).chain(table) {
        if key == message {
            return text.to_string();
        }
        if let Some(prefix) = key.strip_suffix('\u{2026}') {
            if !prefix.is_empty() && message.starts_with(prefix) {
                return format!("{}{}", text.strip_suffix('\u{2026}').unwrap_or(text), &message[prefix.len()..]);
            }
        }
    }
    message.to_string()
}

/// English for the messages that the database, import and PDF code write in Dutch.
const DUTCH_ERRORS: &[(&str, &str)] = &[
    ("De afrekening bestaat niet meer.", "This statement no longer exists."),
    ("De afrekening heeft geen id.", "The statement has no ID."),
    ("De afrekening kon niet worden opgeslagen: …", "The statement could not be saved: …"),
    ("De database is gemaakt met een nieuwere versie van PrintBill.", "The database was created by a newer version of PrintBill."),
    ("De gekozen print bestaat niet meer.", "The selected print no longer exists."),
    ("De print bestaat niet meer.", "This print no longer exists."),
    ("De print kon niet worden opgeslagen: …", "The print could not be saved: …"),
    ("Deze print hoort bij een afgerekend document en kan niet worden verwijderd.", "This print is part of a settled statement and cannot be deleted."),
    ("Deze print hoort bij een afgeronde afrekening en kan niet meer worden aangepast.", "This print is part of a finished statement and can no longer be changed."),
    ("Een afgerekende print kan niet worden teruggezet.", "A settled print cannot be reopened."),
    ("Een afrekening moet minimaal één print bevatten.", "A statement needs at least one print."),
    ("Eén van de geselecteerde prints bestaat niet meer.", "One of the selected prints no longer exists."),
    ("Eén van de geselecteerde prints is al aan een afrekening gekoppeld.", "One of the selected prints is already on a statement."),
    ("Filamentprofiel heeft geen id.", "The filament has no ID."),
    ("Het documentnummer ontbreekt.", "The document number is missing."),
    ("Print heeft geen id.", "The print has no ID."),
    ("Project heeft geen id.", "The project has no ID."),
    ("Afrekeningsregel opslaan mislukt: …", "Could not save the statement line: …"),
    ("Back-up maken mislukt: …", "Could not create the backup: …"),
    ("Back-up opslaan mislukt: …", "Could not save the backup: …"),
    ("Database bijwerken mislukt: …", "Could not update the database: …"),
    ("Database initialiseren mislukt: …", "Could not set up the database: …"),
    ("Database instellen mislukt: …", "Could not configure the database: …"),
    ("Database openen mislukt: …", "Could not open the database: …"),
    ("Database opslaan mislukt: …", "Could not save to the database: …"),
    ("De PDF kon niet worden gemaakt: …", "The PDF could not be created: …"),
    ("De PDF kon niet worden opgeslagen: …", "The PDF could not be saved: …"),
    ("De exportmap kon niet worden gemaakt: …", "The export folder could not be created: …"),
    ("Filament opslaan mislukt: …", "Could not save the filament: …"),
    ("Het bestand bestaat niet (meer).", "The file no longer exists."),
    ("Het bestand kon niet worden gelezen: …", "The file could not be read: …"),
    ("Lettertype laden mislukt: …", "Could not load the font: …"),
    ("Map aanmaken mislukt: …", "Could not create the folder: …"),
    ("Onbekende printstatus: …", "Unknown print status: …"),
    ("Dit bestand is al eerder geïmporteerd.", "This file was imported before."),
    ("Dit bestand is al onderdeel van een geïmporteerde print.", "This file is already part of an imported print."),
    ("Alleen .3mf- en .gcode.3mf-bestanden worden ondersteund.", "Only .3mf and .gcode.3mf files are supported."),
    ("Overgeslagen: het bestand bevat onvoldoende slicerinformatie (niet gesliced). Slicen in Bambu Studio en opnieuw aanbieden.", "Skipped: the file is not sliced. Slice it in Bambu Studio and try again."),
    ("Geïmporteerd: …", "Imported: …"),
];

pub fn error_table() -> &'static [(&'static str, &'static str, &'static str, &'static str, &'static str)] {
    include!("error_translations.rs")
}

#[cfg(test)]
mod error_tests {
    use super::{error_text, Lang};

    #[test]
    fn dutch_errors_follow_the_interface_language() {
        assert_eq!(error_text("Database openen mislukt: x", Lang::En), "Could not open the database: x");
        assert_eq!(error_text("Database openen mislukt: x", Lang::Nl), "Database openen mislukt: x");
        assert_eq!(error_text("unknown", Lang::De), "unknown");
    }
}
