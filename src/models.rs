//! Data model of PrintBill. The fields match the SQLite schema one to one.

#[derive(Clone, Debug, Default)]
pub struct FilamentProfile {
    pub id: Option<i64>,
    pub name: String,
    pub brand: String,
    pub material: String,
    pub color_hex: String,
    pub purchase_price_cents: i64,
    pub roll_weight_g: f64,
    pub remaining_g: Option<f64>,
    pub tray_info_idx: String,
    pub notes: String,
    pub filament_id: String,
    pub price_set: bool,
    pub auto_created: bool,
}

impl FilamentProfile {
    pub fn price_per_kg_cents(&self) -> i64 {
        if self.purchase_price_cents <= 0 || self.roll_weight_g <= 0.0 {
            return 0;
        }
        (self.purchase_price_cents as f64 * 1000.0 / self.roll_weight_g).round() as i64
    }

    pub fn display_name(&self) -> String {
        let mut label = self.name.trim().to_string();
        let material = self.material.trim();
        if label.is_empty() {
            label = material.to_string();
        } else if !material.is_empty() && !label.to_lowercase().contains(&material.to_lowercase()) {
            label = format!("{material} {label}");
        }
        let mut parts: Vec<String> = Vec::new();
        for part in [self.brand.trim(), label.trim()] {
            if !part.is_empty() && !parts.iter().any(|p| p.eq_ignore_ascii_case(part)) {
                parts.push(part.to_string());
            }
        }
        if parts.is_empty() {
            "Filament".to_string()
        } else {
            parts.join(" ")
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct FilamentUsage {
    pub id: Option<i64>,
    pub print_id: Option<i64>,
    pub profile_id: Option<i64>,
    pub name: String,
    pub filament_type: String,
    pub brand: String,
    pub color_hex: String,
    pub grams: f64,
    pub meters: f64,
    pub price_per_kg_cents: i64,
    pub material_cost_cents: i64,
    pub tray_info_idx: String,
    pub filament_id: String,
    pub profile_name: String,
    pub ams_info: String,
    pub price_set: bool,
    pub position: i64,
    pub linked_manually: bool,
    pub raw_json: String,
}

impl FilamentUsage {
    pub fn label(&self) -> String {
        let base = if !self.filament_type.is_empty() {
            self.filament_type.clone()
        } else if !self.name.is_empty() {
            self.name.clone()
        } else if !self.profile_name.is_empty() {
            self.profile_name.clone()
        } else {
            "Filament".to_string()
        };
        if self.brand.is_empty() {
            base
        } else {
            format!("{base} - {}", self.brand)
        }
    }

    pub fn describe(&self) -> String {
        let mut details: Vec<String> = Vec::new();
        if !self.brand.is_empty() {
            details.push(self.brand.clone());
        }
        if !self.color_hex.is_empty() {
            details.push(self.color_hex.clone());
        }
        if self.grams > 0.0 {
            details.push(crate::format::grams(self.grams));
        }
        if details.is_empty() {
            self.label()
        } else {
            format!("{} ({})", self.label(), details.join(", "))
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PrintJob {
    pub id: Option<i64>,
    pub name: String,
    pub imported_at: String,
    pub printer_model: String,
    pub file_path: String,
    pub file_hash: String,
    pub plate_count: i64,
    pub quantity: i64,
    pub print_time_seconds: i64,
    pub thumbnail_path: String,
    pub status: String,
    pub project_id: Option<i64>,
    pub notes: String,
    pub source_type: String,
    pub slicer_version: String,
    pub material_cost_cents: i64,
    pub energy_cost_cents: i64,
    pub machine_cost_cents: i64,
    pub extra_cost_cents: i64,
    pub extra_cost_description: String,
    pub total_cost_cents: i64,
    pub energy_kwh: f64,
    pub electricity_price_cents_per_kwh: i64,
    pub printer_power_watts: i64,
    pub machine_rate_cents_per_hour: i64,
    pub invoice_id: Option<i64>,
    pub paid_at: String,
    pub selected_from_status: String,
    pub warnings: Vec<String>,
    pub metadata: serde_json::Value,
    pub created_at: String,
    pub updated_at: String,
    // Derived values
    pub filaments: Vec<FilamentUsage>,
    pub project_name: String,
    pub materials_summary: String,
    pub total_grams: f64,
    pub invoice_number: String,
}

impl PrintJob {
    pub fn copies(&self) -> i64 {
        self.quantity.max(1)
    }

    pub fn effective_total_cost_cents(&self) -> i64 {
        self.total_cost_cents * self.copies()
    }

    pub fn effective_grams(&self) -> f64 {
        self.total_grams * self.copies() as f64
    }

    pub fn is_paid(&self) -> bool {
        self.status == "paid"
    }

    pub fn missing_price_filaments(&self) -> Vec<&FilamentUsage> {
        self.filaments
            .iter()
            .filter(|f| !f.price_set && f.grams > 0.0)
            .collect()
    }

    pub fn status_label(&self) -> &'static str {
        status_label(&self.status)
    }
}

pub const STATUS_NEW: &str = "new";
pub const STATUS_UNPAID: &str = "unpaid";
pub const STATUS_SELECTED: &str = "selected";
pub const STATUS_PAID: &str = "paid";

pub fn status_label(status: &str) -> &'static str {
    match status {
        STATUS_NEW => "Nieuw",
        STATUS_UNPAID => "Nog niet afgerekend",
        STATUS_SELECTED => "Geselecteerd",
        STATUS_PAID => "Afgerond",
        _ => "Onbekend",
    }
}

pub fn status_label_en(status: &str) -> &'static str {
    match status {
        STATUS_NEW => "New",
        STATUS_UNPAID => "Unpaid",
        STATUS_SELECTED => "Selected",
        STATUS_PAID => "Settled",
        _ => "Unknown",
    }
}

#[derive(Clone, Debug, Default)]
pub struct Project {
    pub id: Option<i64>,
    pub name: String,
    pub school: String,
    pub class_name: String,
    pub project_number: String,
    pub description: String,
    pub project_date: String,
    pub notes: String,
    pub print_count: i64,
    pub total_grams: f64,
    pub total_cost_cents: i64,
}

#[derive(Clone, Debug, Default)]
pub struct InvoiceItem {
    pub id: Option<i64>,
    pub invoice_id: Option<i64>,
    pub print_id: Option<i64>,
    pub position: i64,
    pub quantity: i64,
    pub print_name: String,
    pub project_name: String,
    pub printer_model: String,
    pub filament_summary: String,
    pub filaments_json: String,
    pub total_grams: f64,
    pub print_time_seconds: i64,
    pub material_cost_cents: i64,
    pub energy_cost_cents: i64,
    pub machine_cost_cents: i64,
    pub extra_cost_cents: i64,
    pub total_cents: i64,
    pub thumbnail_path: String,
}

#[derive(Clone, Debug, Default)]
pub struct Invoice {
    pub id: Option<i64>,
    pub document_number: String,
    pub invoice_type: String,
    pub pdf_layout: String,
    pub created_at: String,
    pub user_name: String,
    pub school: String,
    pub class_name: String,
    /// "private" or "company". Empty on old invoices made before schema 8.
    pub customer_type: String,
    pub customer_company_name: String,
    pub customer_first_name: String,
    pub customer_last_name: String,
    pub customer_address: String,
    pub customer_postal_code: String,
    pub customer_city: String,
    pub customer_country: String,
    pub project_id: Option<i64>,
    pub project_name: String,
    pub print_count: i64,
    pub total_grams: f64,
    pub total_time_seconds: i64,
    pub material_cost_cents: i64,
    pub energy_cost_cents: i64,
    pub machine_cost_cents: i64,
    pub extra_cost_cents: i64,
    pub total_cents: i64,
    pub pdf_path: String,
    pub notes: String,
    pub status: String,
    pub updated_at: String,
    pub include_electricity: bool,
    pub include_machine: bool,
    pub include_extra: bool,
    pub items: Vec<InvoiceItem>,
}

impl Invoice {
    pub fn is_company_customer(&self) -> bool {
        self.customer_type.trim().eq_ignore_ascii_case("company")
    }

    /// "First Last" from the separate name fields.
    pub fn customer_person_name(&self) -> String {
        let first = self.customer_first_name.trim();
        let last = self.customer_last_name.trim();
        match (first.is_empty(), last.is_empty()) {
            (false, false) => format!("{first} {last}"),
            (false, true) => first.to_string(),
            (true, false) => last.to_string(),
            (true, true) => String::new(),
        }
    }

    /// Primary customer name: the company name for a company, the person name
    /// for a private customer. Falls back to the old name field.
    pub fn customer_display_name(&self) -> String {
        let company = self.customer_company_name.trim();
        let person = self.customer_person_name();
        if self.is_company_customer() {
            if !company.is_empty() {
                return company.to_string();
            }
            if !person.is_empty() {
                return person;
            }
        } else {
            if !person.is_empty() {
                return person;
            }
            if !company.is_empty() {
                return company.to_string();
            }
        }
        self.user_name.trim().to_string()
    }

    /// Contact person, printed below the company name as "T.a.v.".
    pub fn customer_contact_name(&self) -> Option<String> {
        if !self.is_company_customer() || self.customer_company_name.trim().is_empty() {
            return None;
        }
        let person = self.customer_person_name();
        if person.is_empty() {
            None
        } else {
            Some(person)
        }
    }

    pub fn customer_address_lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for line in self.customer_address.lines() {
            let line = line.trim();
            if !line.is_empty() {
                lines.push(line.to_string());
            }
        }
        let city = format!(
            "{} {}",
            self.customer_postal_code.trim(),
            self.customer_city.trim()
        );
        let city = city.trim();
        if !city.is_empty() {
            lines.push(city.to_string());
        }
        if !self.customer_country.trim().is_empty() {
            lines.push(self.customer_country.trim().to_string());
        }
        lines
    }

    /// True when only the old name/school/class fields hold customer data.
    pub fn uses_legacy_customer(&self) -> bool {
        self.customer_type.trim().is_empty()
            && self.customer_company_name.trim().is_empty()
            && self.customer_person_name().is_empty()
            && self.customer_address.trim().is_empty()
            && self.customer_postal_code.trim().is_empty()
            && self.customer_city.trim().is_empty()
            && self.customer_country.trim().is_empty()
    }

    pub fn has_customer(&self) -> bool {
        !self.customer_display_name().is_empty()
            || !self.customer_address_lines().is_empty()
            || !self.school.trim().is_empty()
            || !self.class_name.trim().is_empty()
    }

    /// Move old name/school/class values into the structured customer fields so
    /// the edit dialog and the PDF use one layout.
    pub fn normalize_customer(&mut self) {
        if !self.uses_legacy_customer() {
            return;
        }
        let legacy_name = self.user_name.trim().to_string();
        let school = self.school.trim().to_string();
        let class_name = self.class_name.trim().to_string();
        if legacy_name.is_empty() && school.is_empty() && class_name.is_empty() {
            return;
        }
        self.customer_type = "private".to_string();
        if !legacy_name.is_empty() {
            match legacy_name.split_once(' ') {
                Some((first, rest)) if !rest.trim().is_empty() => {
                    self.customer_first_name = first.trim().to_string();
                    self.customer_last_name = rest.trim().to_string();
                }
                _ => self.customer_first_name = legacy_name,
            }
        }
        let mut legacy_lines: Vec<String> = Vec::new();
        if !school.is_empty() {
            legacy_lines.push(school);
        }
        if !class_name.is_empty() {
            legacy_lines.push(class_name);
        }
        if !legacy_lines.is_empty() {
            self.customer_address = legacy_lines.join("\n");
        }
        self.user_name.clear();
        self.school.clear();
        self.class_name.clear();
    }
}

#[derive(Clone, Debug, Default)]
pub struct DashboardStats {
    pub print_count: i64,
    pub total_grams: f64,
    pub total_cost_cents: i64,
    pub unpaid_cents: i64,
    pub invoice_count: i64,
    pub new_count: i64,
    pub selected_count: i64,
    pub paid_count: i64,
}

#[derive(Clone, Debug, Default)]
pub struct ImportEvent {
    pub id: i64,
    pub created_at: String,
    pub file_name: String,
    pub status: String,
    pub message: String,
}

impl ImportEvent {
    pub fn is_ok(&self) -> bool {
        self.status == "imported"
    }
}
