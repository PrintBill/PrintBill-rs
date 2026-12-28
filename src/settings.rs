//! Application settings, stored as key/value rows in the SQLite database.

use crate::calc::CostSettings;
use crate::paths::Paths;

#[derive(Clone, Debug, PartialEq)]
pub struct AppSettings {
    pub import_folder: String,
    pub export_folder: String,
    pub backup_folder: String,
    pub auto_import: bool,
    pub auto_backup: bool,
    pub backup_interval_hours: i64,
    pub backup_retention: i64,
    pub default_printer_model: String,
    pub electricity_price_cents_per_kwh: i64,
    pub printer_power_watts: i64,
    pub machine_rate_cents_per_hour: i64,
    pub include_electricity: bool,
    pub include_machine: bool,
    pub include_extra: bool,
    pub extra_cost_description: String,
    pub user_name: String,
    pub school: String,
    pub class_name: String,
    pub invoice_note: String,
    pub document_prefix: String,
    pub ui_accent: String,
    pub ui_language: String,
    pub ui_theme: String,
    /// "professional" adds business details and a billed-to block to the PDF.
    /// "personal" keeps the same layout without those business elements.
    pub app_mode: String,
    pub company_name: String,
    pub company_address: String,
    pub company_postal_code: String,
    pub company_city: String,
    pub company_country: String,
    pub company_phone: String,
    pub company_email: String,
    pub company_website: String,
    pub company_vat: String,
    pub company_iban: String,
    pub company_bic: String,
    pub company_footer: String,
    /// "private" or "company": default customer type for new statements.
    pub customer_type: String,
    pub customer_company_name: String,
    pub customer_first_name: String,
    pub customer_last_name: String,
    pub customer_address: String,
    pub customer_postal_code: String,
    pub customer_city: String,
    pub customer_country: String,
    /// ISO code of the displayed currency. Amounts stay in the same cents.
    pub currency_code: String,
    /// Language for generated PDFs, independent of the interface language.
    pub pdf_language: String,
    /// Default VAT rate in basis points (2100 = 21.00%).
    pub vat_rate_bp: i64,
    pub vat_inclusive_default: bool,
    /// Warning threshold for filament stock in grams.
    pub low_stock_g: f64,
    pub default_printer_id: Option<i64>,
    /// Automatic import of Bambu Studio slices by the background companion.
    pub bambu_enabled: bool,
    pub bambu_auto_import: bool,
    pub bambu_autostart: bool,
    pub bambu_notify: bool,
    /// Slicing the same plate again: "update" the print or add a "new" one.
    pub bambu_reslice: String,
}

impl AppSettings {
    pub fn defaults(paths: &Paths) -> Self {
        Self {
            import_folder: paths.incoming().display().to_string(),
            export_folder: paths.invoices().display().to_string(),
            backup_folder: paths.backups().display().to_string(),
            auto_import: true,
            auto_backup: true,
            backup_interval_hours: 24,
            backup_retention: 20,
            default_printer_model: "Bambu Lab P1S".to_string(),
            electricity_price_cents_per_kwh: 30,
            printer_power_watts: 100,
            machine_rate_cents_per_hour: 0,
            include_electricity: false,
            include_machine: false,
            include_extra: false,
            extra_cost_description: "Overige kosten".to_string(),
            user_name: String::new(),
            school: String::new(),
            class_name: String::new(),
            invoice_note: String::new(),
            document_prefix: "PB".to_string(),
            ui_accent: crate::theme::DEFAULT_ACCENT.to_string(),
            ui_language: "en".to_string(),
            ui_theme: "light".to_string(),
            app_mode: "professional".to_string(),
            company_name: String::new(),
            company_address: String::new(),
            company_postal_code: String::new(),
            company_city: String::new(),
            company_country: String::new(),
            company_phone: String::new(),
            company_email: String::new(),
            company_website: String::new(),
            company_vat: String::new(),
            company_iban: String::new(),
            company_bic: String::new(),
            company_footer: String::new(),
            customer_type: "private".to_string(),
            customer_company_name: String::new(),
            customer_first_name: String::new(),
            customer_last_name: String::new(),
            customer_address: String::new(),
            customer_postal_code: String::new(),
            customer_city: String::new(),
            customer_country: String::new(),
            currency_code: "EUR".to_string(),
            pdf_language: "en".to_string(),
            vat_rate_bp: 0,
            vat_inclusive_default: false,
            low_stock_g: 100.0,
            default_printer_id: None,
            bambu_enabled: true,
            bambu_auto_import: true,
            bambu_autostart: true,
            bambu_notify: true,
            bambu_reslice: "update".to_string(),
        }
    }

    pub fn currency(&self) -> crate::format::Currency {
        crate::format::Currency::from_code(&self.currency_code)
    }

    pub fn pdf_lang(&self) -> crate::i18n::Lang {
        crate::i18n::Lang::from_code(if self.pdf_language.trim().is_empty() {
            &self.ui_language
        } else {
            &self.pdf_language
        })
    }

    pub fn is_professional(&self) -> bool {
        self.app_mode.trim().to_lowercase() != "personal"
    }

    pub fn dark_mode(&self) -> bool {
        self.ui_theme.trim().eq_ignore_ascii_case("dark")
    }

    pub fn cost_settings(&self) -> CostSettings {
        CostSettings {
            include_electricity: self.include_electricity,
            include_machine: self.include_machine,
            include_extra: self.include_extra,
            electricity_price_cents_per_kwh: self.electricity_price_cents_per_kwh,
            printer_power_watts: self.printer_power_watts,
            machine_rate_cents_per_hour: self.machine_rate_cents_per_hour,
            extra_cost_cents: 0,
        }
    }

    pub fn pdf_profile(&self) -> crate::pdf::PdfProfile {
        crate::pdf::PdfProfile {
            professional: self.is_professional(),
            company_name: self.company_name.clone(),
            company_address: self.company_address.clone(),
            company_postal_code: self.company_postal_code.clone(),
            company_city: self.company_city.clone(),
            company_country: self.company_country.clone(),
            company_phone: self.company_phone.clone(),
            company_email: self.company_email.clone(),
            company_website: self.company_website.clone(),
            company_vat: self.company_vat.clone(),
            company_iban: self.company_iban.clone(),
            company_bic: self.company_bic.clone(),
            company_footer: self.company_footer.clone(),
        }
    }

    pub fn load(&mut self, db: &crate::db::Db) {
        let raw = db.all_settings();
        let get = |key: &str| raw.get(&format!("setting.{key}")).cloned();
        macro_rules! text {
            ($field:ident) => {
                if let Some(value) = get(stringify!($field)) {
                    self.$field = value;
                }
            };
        }
        macro_rules! flag {
            ($field:ident) => {
                if let Some(value) = get(stringify!($field)) {
                    self.$field = matches!(
                        value.trim().to_lowercase().as_str(),
                        "1" | "true" | "yes" | "ja" | "on"
                    );
                }
            };
        }
        macro_rules! number {
            ($field:ident) => {
                if let Some(value) = get(stringify!($field)) {
                    if let Ok(parsed) = value.trim().parse::<i64>() {
                        self.$field = parsed;
                    }
                }
            };
        }
        text!(import_folder);
        text!(export_folder);
        text!(backup_folder);
        flag!(auto_import);
        flag!(auto_backup);
        number!(backup_interval_hours);
        number!(backup_retention);
        text!(default_printer_model);
        number!(electricity_price_cents_per_kwh);
        number!(printer_power_watts);
        number!(machine_rate_cents_per_hour);
        flag!(include_electricity);
        flag!(include_machine);
        flag!(include_extra);
        text!(extra_cost_description);
        text!(user_name);
        text!(school);
        text!(class_name);
        text!(invoice_note);
        text!(document_prefix);
        text!(ui_accent);
        text!(ui_language);
        text!(ui_theme);
        text!(app_mode);
        text!(company_name);
        text!(company_address);
        text!(company_postal_code);
        text!(company_city);
        text!(company_country);
        text!(company_phone);
        text!(company_email);
        text!(company_website);
        text!(company_vat);
        text!(company_iban);
        text!(company_bic);
        text!(company_footer);
        text!(customer_type);
        text!(customer_company_name);
        text!(customer_first_name);
        text!(customer_last_name);
        text!(customer_address);
        text!(customer_postal_code);
        text!(customer_city);
        text!(customer_country);
        text!(currency_code);
        text!(pdf_language);
        number!(vat_rate_bp);
        flag!(vat_inclusive_default);
        flag!(bambu_enabled);
        flag!(bambu_auto_import);
        flag!(bambu_autostart);
        flag!(bambu_notify);
        text!(bambu_reslice);
        if let Some(value) = get("low_stock_g") {
            if let Ok(parsed) = value.trim().parse::<f64>() {
                self.low_stock_g = parsed;
            }
        }
        if let Some(value) = get("default_printer_id") {
            self.default_printer_id = value.trim().parse::<i64>().ok();
        }

        if self.currency_code.trim().is_empty() {
            self.currency_code = "EUR".to_string();
        }
        if !matches!(self.currency_code.trim().to_uppercase().as_str(), "EUR" | "USD" | "GBP" | "CHF" | "CAD") {
            self.currency_code = "EUR".to_string();
        }
        self.vat_rate_bp = self.vat_rate_bp.clamp(0, 10_000);
        self.low_stock_g = self.low_stock_g.max(0.0);
        if self.pdf_language.trim().is_empty() {
            self.pdf_language = self.ui_language.clone();
        }

        if self.import_folder.trim().is_empty() {
            self.import_folder = db_paths().incoming().display().to_string();
        }
        if self.export_folder.trim().is_empty() {
            self.export_folder = db_paths().invoices().display().to_string();
        }
        if self.backup_folder.trim().is_empty() {
            self.backup_folder = db_paths().backups().display().to_string();
        }
        self.backup_interval_hours = self.backup_interval_hours.max(1);
        self.backup_retention = self.backup_retention.max(1);
        self.electricity_price_cents_per_kwh = self.electricity_price_cents_per_kwh.max(0);
        self.printer_power_watts = self.printer_power_watts.max(0);
        self.machine_rate_cents_per_hour = self.machine_rate_cents_per_hour.max(0);
        self.document_prefix = crate::format::normalize_prefix(&self.document_prefix);
        if self.app_mode.trim().is_empty() {
            self.app_mode = "professional".to_string();
        }
        if self.ui_theme.trim().is_empty() {
            self.ui_theme = "light".to_string();
        }
        if self.customer_type.trim().is_empty() {
            self.customer_type = "private".to_string();
        }
        // Old databases only had one customer name. Split it once into the
        // separate first and last name fields.
        if self.customer_first_name.trim().is_empty()
            && self.customer_last_name.trim().is_empty()
        {
            let legacy = self.user_name.trim().to_string();
            if !legacy.is_empty() {
                match legacy.split_once(' ') {
                    Some((first, rest)) if !rest.trim().is_empty() => {
                        self.customer_first_name = first.trim().to_string();
                        self.customer_last_name = rest.trim().to_string();
                    }
                    _ => self.customer_first_name = legacy,
                }
            }
        }
        // The old app used a teal accent. Move those databases to the new logo
        // blue once, so the new brand colour is the default style.
        let old_default = self.ui_accent.trim().is_empty()
            || self.ui_accent.trim().eq_ignore_ascii_case("#0F9D8F")
            || self.ui_accent.trim().eq_ignore_ascii_case("#2DD4BF");
        if old_default {
            self.ui_accent = crate::theme::DEFAULT_ACCENT.to_string();
        }
    }

    pub fn save(&self, db: &crate::db::Db) -> Result<(), String> {
        let mut payload: Vec<(String, String)> = Vec::new();
        macro_rules! put {
            ($field:ident) => {
                payload.push((
                    format!("setting.{}", stringify!($field)),
                    self.$field.to_string(),
                ));
            };
        }
        macro_rules! putbool {
            ($field:ident) => {
                payload.push((
                    format!("setting.{}", stringify!($field)),
                    if self.$field { "1".to_string() } else { "0".to_string() },
                ));
            };
        }
        put!(import_folder);
        put!(export_folder);
        put!(backup_folder);
        putbool!(auto_import);
        putbool!(auto_backup);
        put!(backup_interval_hours);
        put!(backup_retention);
        put!(default_printer_model);
        put!(electricity_price_cents_per_kwh);
        put!(printer_power_watts);
        put!(machine_rate_cents_per_hour);
        putbool!(include_electricity);
        putbool!(include_machine);
        putbool!(include_extra);
        put!(extra_cost_description);
        put!(user_name);
        put!(school);
        put!(class_name);
        put!(invoice_note);
        put!(document_prefix);
        put!(ui_accent);
        put!(ui_language);
        put!(ui_theme);
        put!(app_mode);
        put!(company_name);
        put!(company_address);
        put!(company_postal_code);
        put!(company_city);
        put!(company_country);
        put!(company_phone);
        put!(company_email);
        put!(company_website);
        put!(company_vat);
        put!(company_iban);
        put!(company_bic);
        put!(company_footer);
        put!(customer_type);
        put!(customer_company_name);
        put!(customer_first_name);
        put!(customer_last_name);
        put!(customer_address);
        put!(customer_postal_code);
        put!(customer_city);
        put!(customer_country);
        put!(currency_code);
        put!(pdf_language);
        put!(vat_rate_bp);
        putbool!(vat_inclusive_default);
        putbool!(bambu_enabled);
        putbool!(bambu_auto_import);
        putbool!(bambu_autostart);
        putbool!(bambu_notify);
        put!(bambu_reslice);
        payload.push(("setting.low_stock_g".to_string(), self.low_stock_g.to_string()));
        payload.push((
            "setting.default_printer_id".to_string(),
            self.default_printer_id.map(|v| v.to_string()).unwrap_or_default(),
        ));
        db.set_settings(&payload)
    }
}

fn db_paths() -> Paths {
    Paths::new()
}
