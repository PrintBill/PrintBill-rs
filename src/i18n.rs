//! Two interface languages. The Dutch text and the English text live together
//! at the place where they are used, so no text can go missing.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Nl,
}

impl Lang {
    pub fn pick(&self, nl: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Nl => nl,
            Lang::En => en,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Lang::Nl => "nl",
            Lang::En => "en",
        }
    }

    pub fn from_code(code: &str) -> Lang {
        if code.trim().to_lowercase().starts_with("nl") {
            Lang::Nl
        } else {
            Lang::En
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Lang::Nl => "Nederlands",
            Lang::En => "English",
        }
    }
}
