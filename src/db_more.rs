//! Schema v10 and v11 additions: filament purchases and stock movements, electricity
//! profiles, multiple printers, custom costs, clients, quotes, orders, VAT,
//! payment details, units on quote/order lines and Bambu Studio slices. Migrations only add tables
//! and columns, so existing data is kept in place.

use chrono::Datelike;
use rusqlite::{params, OptionalExtension, Row};

use crate::db::{Db, DbResult};
use crate::format;
use crate::models::*;

pub const SCHEMA_VERSION: i64 = 11;

pub fn migrate(db: &Db) -> DbResult<()> {
    let version: i64 = db
        .conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap_or(0);
    if version > SCHEMA_VERSION {
        return Err("The database was created by a newer PrintBill version.".to_string());
    }
    db.conn
        .execute_batch(
            r#"
CREATE TABLE IF NOT EXISTS filament_purchases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id INTEGER REFERENCES filament_profiles(id) ON DELETE SET NULL,
    purchase_date TEXT NOT NULL DEFAULT '',
    brand TEXT NOT NULL DEFAULT '',
    name TEXT NOT NULL DEFAULT '',
    material TEXT NOT NULL DEFAULT '',
    color_hex TEXT NOT NULL DEFAULT '#808080',
    price_cents INTEGER NOT NULL DEFAULT 0,
    quantity_g REAL NOT NULL DEFAULT 1000,
    rolls INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_filament_purchases_profile ON filament_purchases(profile_id);

CREATE TABLE IF NOT EXISTS filament_stock_usage (
    print_id INTEGER NOT NULL REFERENCES prints(id) ON DELETE CASCADE,
    usage_key TEXT NOT NULL,
    profile_id INTEGER REFERENCES filament_profiles(id) ON DELETE SET NULL,
    grams REAL NOT NULL DEFAULT 0,
    PRIMARY KEY (print_id, usage_key)
);

CREATE TABLE IF NOT EXISTS electricity_profiles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    price_cents_per_kwh INTEGER NOT NULL DEFAULT 0,
    is_default INTEGER NOT NULL DEFAULT 0,
    archived INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS printers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    brand TEXT NOT NULL DEFAULT '',
    model TEXT NOT NULL DEFAULT '',
    max_power_watts INTEGER NOT NULL DEFAULT 0,
    electricity_profile_id INTEGER REFERENCES electricity_profiles(id) ON DELETE SET NULL,
    machine_rate_cents_per_hour INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS custom_costs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    amount_cents INTEGER NOT NULL DEFAULT 0,
    cost_date TEXT NOT NULL DEFAULT '',
    print_id INTEGER REFERENCES prints(id) ON DELETE SET NULL,
    project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS clients (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    contact_person TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    address TEXT NOT NULL DEFAULT '',
    postal_code TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    country TEXT NOT NULL DEFAULT '',
    vat_number TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    archived INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS quotes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    quote_number TEXT NOT NULL UNIQUE,
    client_id INTEGER REFERENCES clients(id) ON DELETE SET NULL,
    title TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'draft',
    quote_date TEXT NOT NULL DEFAULT '',
    valid_until TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    vat_rate_bp INTEGER NOT NULL DEFAULT 0,
    vat_inclusive INTEGER NOT NULL DEFAULT 0,
    subtotal_cents INTEGER NOT NULL DEFAULT 0,
    total_cents INTEGER NOT NULL DEFAULT 0,
    order_id INTEGER,
    pdf_path TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS quote_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    quote_id INTEGER NOT NULL REFERENCES quotes(id) ON DELETE CASCADE,
    position INTEGER NOT NULL DEFAULT 1,
    description TEXT NOT NULL DEFAULT '',
    quantity INTEGER NOT NULL DEFAULT 1,
    unit TEXT NOT NULL DEFAULT 'piece',
    unit_price_cents INTEGER NOT NULL DEFAULT 0,
    cost_cents INTEGER NOT NULL DEFAULT 0,
    print_id INTEGER REFERENCES prints(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS orders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_number TEXT NOT NULL UNIQUE,
    client_id INTEGER REFERENCES clients(id) ON DELETE SET NULL,
    quote_id INTEGER,
    title TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'new',
    order_date TEXT NOT NULL DEFAULT '',
    deadline TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    vat_rate_bp INTEGER NOT NULL DEFAULT 0,
    vat_inclusive INTEGER NOT NULL DEFAULT 0,
    total_cents INTEGER NOT NULL DEFAULT 0,
    cost_cents INTEGER NOT NULL DEFAULT 0,
    invoice_id INTEGER,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS order_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    position INTEGER NOT NULL DEFAULT 1,
    description TEXT NOT NULL DEFAULT '',
    quantity INTEGER NOT NULL DEFAULT 1,
    unit TEXT NOT NULL DEFAULT 'piece',
    unit_price_cents INTEGER NOT NULL DEFAULT 0,
    cost_cents INTEGER NOT NULL DEFAULT 0,
    print_id INTEGER REFERENCES prints(id) ON DELETE SET NULL
);
"#,
        )
        .map_err(|e| format!("Database bijwerken mislukt: {e}"))?;

    let print_columns: [(&str, &str); 3] = [
        ("printer_id", "INTEGER REFERENCES printers(id) ON DELETE SET NULL"),
        ("electricity_profile_id", "INTEGER REFERENCES electricity_profiles(id) ON DELETE SET NULL"),
        ("custom_cost_cents", "INTEGER NOT NULL DEFAULT 0"),
    ];
    for (column, definition) in print_columns {
        ensure_column(db, "prints", column, definition)?;
    }
    let profile_columns: [(&str, &str); 2] = [
        ("status", "TEXT NOT NULL DEFAULT 'active'"),
        ("purchase_date", "TEXT NOT NULL DEFAULT ''"),
    ];
    for (column, definition) in profile_columns {
        ensure_column(db, "filament_profiles", column, definition)?;
    }
    let invoice_columns: [(&str, &str); 11] = [
        ("payment_status", "TEXT NOT NULL DEFAULT 'open'"),
        ("amount_paid_cents", "INTEGER NOT NULL DEFAULT 0"),
        ("due_date", "TEXT NOT NULL DEFAULT ''"),
        ("paid_date", "TEXT NOT NULL DEFAULT ''"),
        ("vat_rate_bp", "INTEGER NOT NULL DEFAULT 0"),
        ("vat_inclusive", "INTEGER NOT NULL DEFAULT 0"),
        ("language", "TEXT NOT NULL DEFAULT ''"),
        ("currency_code", "TEXT NOT NULL DEFAULT ''"),
        ("client_id", "INTEGER"),
        ("order_id", "INTEGER"),
        ("quote_id", "INTEGER"),
    ];
    for (column, definition) in invoice_columns {
        ensure_column(db, "invoices", column, definition)?;
    }
    // Schema v10: archive flag on electricity profiles and a unit per quote/order line.
    ensure_column(db, "electricity_profiles", "archived", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(db, "quote_items", "unit", "TEXT NOT NULL DEFAULT 'piece'")?;
    ensure_column(db, "order_items", "unit", "TEXT NOT NULL DEFAULT 'piece'")?;
    // Schema v11: slices found by the Bambu Studio companion.
    db.conn
        .execute_batch(
            r#"
CREATE TABLE IF NOT EXISTS slice_jobs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    session TEXT NOT NULL DEFAULT '',
    slot TEXT NOT NULL DEFAULT '',
    content_hash TEXT NOT NULL DEFAULT '',
    title TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL,
    message TEXT NOT NULL DEFAULT '',
    print_id INTEGER REFERENCES prints(id) ON DELETE SET NULL,
    payload TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX IF NOT EXISTS idx_slice_jobs_slot ON slice_jobs(session, slot);
CREATE INDEX IF NOT EXISTS idx_prints_hash ON prints(file_hash);
"#,
        )
        .map_err(|e| format!("Database bijwerken mislukt: {e}"))?;
    db.conn
        .execute_batch("PRAGMA user_version = 11")
        .map_err(|e| format!("Database bijwerken mislukt: {e}"))?;
    Ok(())
}

fn ensure_column(db: &Db, table: &str, column: &str, definition: &str) -> DbResult<()> {
    let mut stmt = db
        .conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| e.to_string())?;
    let exists = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .flatten()
        .any(|name| name == column);
    if !exists {
        db.conn
            .execute(&format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"), [])
            .map_err(|e| format!("Kolom {column} toevoegen mislukt: {e}"))?;
    }
    Ok(())
}

impl Db {
    // -- migration helpers for new tables in reset --------------------
    pub fn reset_extra_tables(&self) -> DbResult<()> {
        for table in [
            "filament_stock_usage",
            "filament_purchases",
            "electricity_profiles",
            "printers",
            "custom_costs",
            "order_items",
            "orders",
            "quote_items",
            "quotes",
            "clients",
        ] {
            self.conn
                .execute(&format!("DELETE FROM {table}"), [])
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    // -- electricity profiles -----------------------------------------
    pub fn list_electricity_profiles(&self) -> Vec<ElectricityProfile> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT * FROM electricity_profiles ORDER BY is_default DESC, name COLLATE NOCASE, id",
        ) {
            if let Ok(rows) = stmt.query_map([], row_to_energy) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn get_electricity_profile(&self, id: i64) -> Option<ElectricityProfile> {
        self.conn
            .query_row("SELECT * FROM electricity_profiles WHERE id=?1", [id], row_to_energy)
            .optional()
            .ok()
            .flatten()
    }

    pub fn default_electricity_profile(&self) -> Option<ElectricityProfile> {
        let profiles: Vec<ElectricityProfile> = self
            .list_electricity_profiles()
            .into_iter()
            .filter(|p| !p.archived)
            .collect();
        profiles
            .iter()
            .find(|p| p.is_default)
            .cloned()
            .or_else(|| profiles.into_iter().next())
    }

    /// Names of printers that currently use this electricity profile.
    pub fn electricity_profile_printers(&self, id: i64) -> Vec<String> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT name FROM printers WHERE electricity_profile_id=?1 ORDER BY name COLLATE NOCASE, id",
        ) {
            if let Ok(rows) = stmt.query_map([id], |row| row.get::<_, String>(0)) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    fn ensure_default_electricity_profile(tx: &rusqlite::Transaction<'_>) -> DbResult<()> {
        let active: i64 = tx
            .query_row("SELECT COUNT(*) FROM electricity_profiles WHERE archived=0", [], |row| row.get(0))
            .unwrap_or(0);
        if active == 0 {
            let _ = tx.execute("UPDATE electricity_profiles SET is_default=0 WHERE archived=1", []);
            return Ok(());
        }
        let has_default: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM electricity_profiles WHERE is_default=1 AND archived=0",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if has_default == 0 {
            tx.execute(
                "UPDATE electricity_profiles SET is_default=1 WHERE id=(SELECT id FROM electricity_profiles WHERE archived=0 ORDER BY id LIMIT 1)",
                [],
            )
            .map_err(|e| e.to_string())?;
        }
        let _ = tx.execute("UPDATE electricity_profiles SET is_default=0 WHERE archived=1", []);
        Ok(())
    }

    pub fn save_electricity_profile(&self, profile: &ElectricityProfile) -> DbResult<i64> {
        if profile.name.trim().is_empty() {
            return Err("Give the electricity profile a name.".to_string());
        }
        let stamp = format::now_iso();
        let make_default = profile.is_default && !profile.archived;
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        if make_default {
            tx.execute("UPDATE electricity_profiles SET is_default=0", []).map_err(|e| e.to_string())?;
        }
        let id = if let Some(id) = profile.id {
            tx.execute(
                "UPDATE electricity_profiles SET name=?, price_cents_per_kwh=?, is_default=?, archived=?, notes=?, updated_at=? WHERE id=?",
                params![profile.name.trim(), profile.price_cents_per_kwh.max(0), if make_default { 1 } else { 0 }, if profile.archived { 1 } else { 0 }, profile.notes, stamp, id],
            ).map_err(|e| e.to_string())?;
            id
        } else {
            tx.execute(
                "INSERT INTO electricity_profiles(name, price_cents_per_kwh, is_default, archived, notes, created_at, updated_at) VALUES (?,?,?,?,?,?,?)",
                params![profile.name.trim(), profile.price_cents_per_kwh.max(0), if make_default { 1 } else { 0 }, if profile.archived { 1 } else { 0 }, profile.notes, stamp, stamp],
            ).map_err(|e| e.to_string())?;
            tx.last_insert_rowid()
        };
        Self::ensure_default_electricity_profile(&tx)?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(id)
    }

    /// Archive or restore an electricity profile. An archived profile disappears
    /// from the picker for new work, while existing prints keep their snapshot.
    pub fn archive_electricity_profile(&self, id: i64, archived: bool) -> DbResult<()> {
        let stamp = format::now_iso();
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE electricity_profiles SET archived=?, is_default=CASE WHEN ?=1 THEN 0 ELSE is_default END, updated_at=? WHERE id=?",
            params![if archived { 1 } else { 0 }, if archived { 1 } else { 0 }, stamp, id],
        )
        .map_err(|e| e.to_string())?;
        Self::ensure_default_electricity_profile(&tx)?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_electricity_profile(&self, id: i64) -> DbResult<()> {
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let linked: i64 = tx
            .query_row("SELECT COUNT(*) FROM printers WHERE electricity_profile_id=?1", [id], |row| row.get(0))
            .unwrap_or(0);
        if linked > 0 {
            return Err("This electricity profile is linked to a printer. Assign another profile first or archive it.".to_string());
        }
        // Historical prints keep their own tariff and power snapshot. Clear the
        // optional link so the delete never fails on a foreign key.
        tx.execute("UPDATE prints SET electricity_profile_id=NULL WHERE electricity_profile_id=?1", [id])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM electricity_profiles WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        Self::ensure_default_electricity_profile(&tx)?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Create a default profile and printer once, based on the existing
    /// single-printer settings, so old installations keep their rates.
    pub fn ensure_energy_defaults(&self, settings: &crate::settings::AppSettings) -> DbResult<()> {
        let active_count = self
            .list_electricity_profiles()
            .into_iter()
            .filter(|p| !p.archived)
            .count();
        if active_count == 0 {
            self.save_electricity_profile(&ElectricityProfile {
                name: "Standard".to_string(),
                price_cents_per_kwh: settings.electricity_price_cents_per_kwh,
                is_default: true,
                archived: false,
                notes: String::new(),
                ..Default::default()
            })?;
        }
        if self.list_printers(true).is_empty() {
            let profile = self.default_electricity_profile();
            self.save_printer(&Printer {
                name: settings.default_printer_model.clone(),
                brand: String::new(),
                model: settings.default_printer_model.clone(),
                max_power_watts: settings.printer_power_watts,
                electricity_profile_id: profile.and_then(|p| p.id),
                machine_rate_cents_per_hour: settings.machine_rate_cents_per_hour,
                active: true,
                notes: String::new(),
                ..Default::default()
            })?;
        }
        Ok(())
    }

    // -- printers -----------------------------------------------------
    pub fn list_printers(&self, include_archived: bool) -> Vec<Printer> {
        let mut out = Vec::new();
        let sql = if include_archived {
            "SELECT * FROM printers ORDER BY active DESC, name COLLATE NOCASE, id"
        } else {
            "SELECT * FROM printers WHERE active=1 ORDER BY name COLLATE NOCASE, id"
        };
        if let Ok(mut stmt) = self.conn.prepare(sql) {
            if let Ok(rows) = stmt.query_map([], row_to_printer) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn get_printer(&self, id: i64) -> Option<Printer> {
        self.conn
            .query_row("SELECT * FROM printers WHERE id=?1", [id], row_to_printer)
            .optional()
            .ok()
            .flatten()
    }

    pub fn save_printer(&self, printer: &Printer) -> DbResult<i64> {
        if printer.name.trim().is_empty() {
            return Err("Give the printer a name.".to_string());
        }
        let stamp = format::now_iso();
        if let Some(id) = printer.id {
            self.conn
                .execute(
                    "UPDATE printers SET name=?, brand=?, model=?, max_power_watts=?, electricity_profile_id=?,
                     machine_rate_cents_per_hour=?, active=?, notes=?, updated_at=? WHERE id=?",
                    params![
                        printer.name.trim(),
                        printer.brand.trim(),
                        printer.model.trim(),
                        printer.max_power_watts.max(0),
                        printer.electricity_profile_id,
                        printer.machine_rate_cents_per_hour.max(0),
                        if printer.active { 1 } else { 0 },
                        printer.notes,
                        stamp,
                        id
                    ],
                )
                .map_err(|e| e.to_string())?;
            Ok(id)
        } else {
            self.conn
                .execute(
                    "INSERT INTO printers(name, brand, model, max_power_watts, electricity_profile_id,
                     machine_rate_cents_per_hour, active, notes, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?,?,?)",
                    params![
                        printer.name.trim(),
                        printer.brand.trim(),
                        printer.model.trim(),
                        printer.max_power_watts.max(0),
                        printer.electricity_profile_id,
                        printer.machine_rate_cents_per_hour.max(0),
                        if printer.active { 1 } else { 0 },
                        printer.notes,
                        stamp,
                        stamp
                    ],
                )
                .map_err(|e| e.to_string())?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    pub fn printer_print_count(&self, id: i64) -> i64 {
        self.conn
            .query_row("SELECT COUNT(*) FROM prints WHERE printer_id=?1", [id], |row| row.get(0))
            .unwrap_or(0)
    }

    /// Delete a printer without damaging history: prints keep their model and
    /// cost snapshot, only the optional link is cleared. The default printer
    /// setting is cleared when it pointed to this printer.
    pub fn delete_printer(&self, id: i64) -> DbResult<()> {
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        tx.execute("UPDATE prints SET printer_id=NULL WHERE printer_id=?1", [id])
            .map_err(|e| e.to_string())?;
        tx.execute(
            "DELETE FROM settings WHERE key='setting.default_printer_id' AND value=?1",
            [id.to_string()],
        )
        .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM printers WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn printer_for_import(&self, model: &str, default_id: Option<i64>) -> Option<Printer> {
        let printers = self.list_printers(true);
        if !model.trim().is_empty() {
            if let Some(found) = printers.iter().find(|p| {
                p.model.trim().eq_ignore_ascii_case(model.trim())
                    || p.name.trim().eq_ignore_ascii_case(model.trim())
            }) {
                return Some(found.clone());
            }
        }
        if let Some(id) = default_id {
            if let Some(found) = printers.iter().find(|p| p.id == Some(id)) {
                return Some(found.clone());
            }
        }
        printers.into_iter().find(|p| p.active)
    }

    // -- filament purchases and stock --------------------------------
    pub fn list_filament_purchases(&self, profile_id: Option<i64>) -> Vec<FilamentPurchase> {
        let mut out = Vec::new();
        let sql = if profile_id.is_some() {
            "SELECT * FROM filament_purchases WHERE profile_id=?1 ORDER BY purchase_date DESC, id DESC"
        } else {
            "SELECT * FROM filament_purchases ORDER BY purchase_date DESC, id DESC"
        };
        if let Ok(mut stmt) = self.conn.prepare(sql) {
            let rows = if let Some(id) = profile_id {
                stmt.query_map([id], row_to_purchase).map(|r| r.flatten().collect::<Vec<_>>())
            } else {
                stmt.query_map([], row_to_purchase).map(|r| r.flatten().collect::<Vec<_>>())
            };
            if let Ok(rows) = rows {
                out = rows;
            }
        }
        out
    }

    pub fn add_filament_purchase(&self, purchase: &FilamentPurchase) -> DbResult<i64> {
        let stamp = format::now_iso();
        let date = if purchase.purchase_date.trim().is_empty() {
            format::today_iso()
        } else {
            purchase.purchase_date.clone()
        };
        self.conn
            .execute(
                "INSERT INTO filament_purchases(profile_id, purchase_date, brand, name, material, color_hex,
                 price_cents, quantity_g, rolls, created_at) VALUES (?,?,?,?,?,?,?,?,?,?)",
                params![
                    purchase.profile_id,
                    date,
                    purchase.brand,
                    purchase.name,
                    purchase.material,
                    purchase.color_hex,
                    purchase.price_cents.max(0),
                    purchase.quantity_g.max(1.0),
                    purchase.rolls.max(1),
                    stamp
                ],
            )
            .map_err(|e| e.to_string())?;
        let id = self.conn.last_insert_rowid();
        if let Some(profile_id) = purchase.profile_id {
            self.apply_purchase_to_profile(profile_id, id)?;
        }
        Ok(id)
    }

    pub fn delete_filament_purchase(&self, id: i64) -> DbResult<()> {
        let row: Option<(Option<i64>, f64, i64)> = self
            .conn
            .query_row(
                "SELECT profile_id, quantity_g, rolls FROM filament_purchases WHERE id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, Option<i64>>(2)?.unwrap_or(1))),
            )
            .optional()
            .ok()
            .flatten();
        self.conn
            .execute("DELETE FROM filament_purchases WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        if let Some((Some(profile_id), quantity_g, rolls)) = row {
            if let Some(mut profile) = self.get_filament(profile_id) {
                let current = profile.remaining_g.unwrap_or(profile.roll_weight_g);
                profile.remaining_g = Some((current - quantity_g * rolls.max(1) as f64).max(0.0));
                self.update_filament(&profile)?;
            }
            self.refresh_profile_average(profile_id)?;
        }
        Ok(())
    }

    fn apply_purchase_to_profile(&self, profile_id: i64, purchase_id: i64) -> DbResult<()> {
        let Some(purchase) = self
            .list_filament_purchases(Some(profile_id))
            .into_iter()
            .find(|p| p.id == Some(purchase_id))
        else {
            return Ok(());
        };
        if let Some(mut profile) = self.get_filament(profile_id) {
            let current = profile.remaining_g.unwrap_or(profile.roll_weight_g);
            let added_g = purchase.quantity_g * purchase.rolls.max(1) as f64;
            profile.remaining_g = Some(current + added_g);
            if profile.purchase_date.trim().is_empty() {
                profile.purchase_date = purchase.purchase_date.clone();
            }
            if let Some(avg_kg) = self.average_purchase_price_per_kg_cents(profile_id) {
                if profile.roll_weight_g > 0.0 {
                    profile.purchase_price_cents = ((avg_kg as f64) * profile.roll_weight_g / 1000.0).round() as i64;
                    profile.price_set = profile.purchase_price_cents > 0;
                }
            }
            self.update_filament(&profile)?;
        }
        Ok(())
    }

    fn refresh_profile_average(&self, profile_id: i64) -> DbResult<()> {
        if let Some(mut profile) = self.get_filament(profile_id) {
            if let Some(avg_kg) = self.average_purchase_price_per_kg_cents(profile_id) {
                profile.purchase_price_cents = ((avg_kg as f64) * profile.roll_weight_g / 1000.0).round() as i64;
                profile.price_set = profile.purchase_price_cents > 0;
            }
            self.update_filament(&profile)?;
        }
        Ok(())
    }

    pub fn average_purchase_price_per_kg_cents(&self, profile_id: i64) -> Option<i64> {
        self.conn
            .query_row(
                "SELECT COALESCE(SUM(price_cents * MAX(COALESCE(rolls,1),1)),0), COALESCE(SUM(quantity_g * MAX(COALESCE(rolls,1),1)),0) FROM filament_purchases WHERE profile_id=?1",
                [profile_id],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, f64>(1)?)),
            )
            .ok()
            .and_then(|(price, grams)| if grams > 0.0 { Some((price as f64 * 1000.0 / grams).round() as i64) } else { None })
    }

    pub fn total_filament_spent_cents(&self) -> i64 {
        self.conn
            .query_row("SELECT COALESCE(SUM(price_cents * MAX(COALESCE(rolls,1),1)),0) FROM filament_purchases", [], |row| row.get(0))
            .unwrap_or(0)
    }

    pub fn low_stock_filaments(&self, threshold_g: f64) -> Vec<FilamentProfile> {
        self.list_filaments("")
            .into_iter()
            .filter(|p| p.status_label() == "active")
            .filter(|p| p.remaining_g.map(|g| g <= threshold_g).unwrap_or(false))
            .collect()
    }

    pub fn total_consumption_by_material(&self) -> Vec<MaterialUsage> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT COALESCE(NULLIF(pf.filament_type,''),'Unknown') AS mat,
                    COALESCE(SUM(pf.grams * p.quantity),0), COALESCE(SUM(pf.material_cost_cents * p.quantity),0)
             FROM print_filaments pf JOIN prints p ON p.id=pf.print_id
             GROUP BY mat ORDER BY 2 DESC",
        ) {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok(MaterialUsage {
                    material: row.get(0)?,
                    grams: row.get(1)?,
                    cost_cents: row.get(2)?,
                })
            }) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn total_consumption_by_color(&self) -> Vec<ColorUsage> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT pf.color_hex, COALESCE(NULLIF(pf.filament_type,''),'Unknown'),
                    COALESCE(SUM(pf.grams * p.quantity),0), COALESCE(SUM(pf.material_cost_cents * p.quantity),0)
             FROM print_filaments pf JOIN prints p ON p.id=pf.print_id
             GROUP BY pf.color_hex, pf.filament_type ORDER BY 3 DESC",
        ) {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok(ColorUsage {
                    color_hex: row.get(0)?,
                    material: row.get(1)?,
                    grams: row.get(2)?,
                    cost_cents: row.get(3)?,
                })
            }) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn consumption_by_material_range(&self, from: &str, to: &str) -> Vec<MaterialUsage> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT COALESCE(NULLIF(pf.filament_type,''),'Unknown'),
                    COALESCE(SUM(pf.grams * p.quantity),0), COALESCE(SUM(pf.material_cost_cents * p.quantity),0)
             FROM print_filaments pf JOIN prints p ON p.id=pf.print_id
             WHERE substr(p.imported_at,1,10) >= ?1 AND substr(p.imported_at,1,10) <= ?2
             GROUP BY COALESCE(NULLIF(pf.filament_type,''),'Unknown') ORDER BY 2 DESC",
        ) {
            if let Ok(rows) = stmt.query_map(params![from, to], |row| {
                Ok(MaterialUsage { material: row.get(0)?, grams: row.get(1)?, cost_cents: row.get(2)? })
            }) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn consumption_by_color_range(&self, from: &str, to: &str) -> Vec<ColorUsage> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT pf.color_hex, COALESCE(NULLIF(pf.filament_type,''),'Unknown'),
                    COALESCE(SUM(pf.grams * p.quantity),0), COALESCE(SUM(pf.material_cost_cents * p.quantity),0)
             FROM print_filaments pf JOIN prints p ON p.id=pf.print_id
             WHERE substr(p.imported_at,1,10) >= ?1 AND substr(p.imported_at,1,10) <= ?2
             GROUP BY pf.color_hex, pf.filament_type ORDER BY 3 DESC",
        ) {
            if let Ok(rows) = stmt.query_map(params![from, to], |row| {
                Ok(ColorUsage { color_hex: row.get(0)?, material: row.get(1)?, grams: row.get(2)?, cost_cents: row.get(3)? })
            }) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn printer_usage_range(&self, from: &str, to: &str) -> Vec<PrinterUsage> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT COALESCE(pr.name, NULLIF(p.printer_model,''), 'Unassigned') AS printer_name,
                    COALESCE(SUM(p.quantity),0),
                    COALESCE(SUM(p.print_time_seconds * p.quantity),0),
                    COALESCE(SUM(p.energy_kwh * p.quantity),0),
                    COALESCE(SUM(p.energy_cost_cents * p.quantity),0),
                    COALESCE(SUM(p.material_cost_cents * p.quantity),0),
                    COALESCE(SUM(p.total_cost_cents * p.quantity),0)
             FROM prints p LEFT JOIN printers pr ON pr.id=p.printer_id
             WHERE substr(p.imported_at,1,10) >= ?1 AND substr(p.imported_at,1,10) <= ?2
             GROUP BY COALESCE(pr.name, NULLIF(p.printer_model,''), 'Unassigned')
             ORDER BY 7 DESC",
        ) {
            if let Ok(rows) = stmt.query_map(params![from, to], |row| {
                Ok(PrinterUsage {
                    printer_name: row.get(0)?,
                    print_count: row.get(1)?,
                    time_seconds: row.get(2)?,
                    energy_kwh: row.get(3)?,
                    energy_cents: row.get(4)?,
                    material_cents: row.get(5)?,
                    total_cents: row.get(6)?,
                })
            }) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    /// Update stock after a print is inserted, edited or has its quantity
    /// changed. A ledger keyed by print and filament position makes this
    /// idempotent: calling it twice never deducts the same grams twice.
    pub fn reconcile_print_stock(&self, print_id: i64) -> DbResult<()> {
        let quantity: i64 = self
            .conn
            .query_row("SELECT COALESCE(quantity,1) FROM prints WHERE id=?1", [print_id], |row| row.get(0))
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or(1)
            .max(1);
        let mut current: Vec<(String, Option<i64>, f64)> = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT position, profile_id, grams FROM print_filaments WHERE print_id=?1 ORDER BY position, id")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([print_id], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, Option<i64>>(1)?, row.get::<_, f64>(2)?))
                })
                .map_err(|e| e.to_string())?;
            for row in rows.flatten() {
                let key = format!("{}:{}", row.0, row.1.unwrap_or(0));
                current.push((key, row.1, row.2 * quantity as f64));
            }
        }
        let mut previous: Vec<(String, Option<i64>, f64)> = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT usage_key, profile_id, grams FROM filament_stock_usage WHERE print_id=?1")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([print_id], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?, row.get::<_, f64>(2)?))
                })
                .map_err(|e| e.to_string())?;
            for row in rows.flatten() {
                previous.push(row);
            }
        }
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        // Refund keys that no longer exist or changed.
        for (key, profile_id, old_grams) in &previous {
            let new_grams = current
                .iter()
                .find(|(k, _, _)| k == key)
                .map(|(_, _, g)| *g)
                .unwrap_or(0.0);
            let delta = new_grams - old_grams;
            if delta.abs() > 0.0001 {
                if let Some(profile_id) = profile_id {
                    let _ = tx.execute(
                        "UPDATE filament_profiles SET remaining_g = MAX(0, COALESCE(remaining_g, roll_weight_g) - ?1) WHERE id=?2",
                        params![delta, profile_id],
                    );
                }
            }
            if new_grams <= 0.0 {
                tx.execute(
                    "DELETE FROM filament_stock_usage WHERE print_id=?1 AND usage_key=?2",
                    params![print_id, key],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        for (key, profile_id, new_grams) in &current {
            let old_grams = previous
                .iter()
                .find(|(k, _, _)| k == key)
                .map(|(_, _, g)| *g)
                .unwrap_or(0.0);
            let delta = new_grams - old_grams;
            if delta.abs() > 0.0001 {
                if let Some(profile_id) = profile_id {
                    let _ = tx.execute(
                        "UPDATE filament_profiles SET remaining_g = MAX(0, COALESCE(remaining_g, roll_weight_g) - ?1) WHERE id=?2",
                        params![delta, profile_id],
                    );
                }
                tx.execute(
                    "INSERT INTO filament_stock_usage(print_id, usage_key, profile_id, grams) VALUES (?,?,?,?)
                     ON CONFLICT(print_id, usage_key) DO UPDATE SET profile_id=excluded.profile_id, grams=excluded.grams",
                    params![print_id, key, profile_id, new_grams],
                )
                .map_err(|e| e.to_string())?;
            } else if old_grams <= 0.0 {
                tx.execute(
                    "INSERT INTO filament_stock_usage(print_id, usage_key, profile_id, grams) VALUES (?,?,?,?)
                     ON CONFLICT(print_id, usage_key) DO UPDATE SET profile_id=excluded.profile_id, grams=excluded.grams",
                    params![print_id, key, profile_id, new_grams],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        // Mark rolls that ran out as used up.
        let _ = self.conn.execute(
            "UPDATE filament_profiles SET status='used_up'
             WHERE status='active' AND remaining_g IS NOT NULL AND remaining_g <= 0.01",
            [],
        );
        Ok(())
    }

    pub fn release_print_stock(&self, print_id: i64) -> DbResult<()> {
        let previous = self
            .list_stock_usage(print_id);
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        for (_, profile_id, grams) in previous {
            if let Some(profile_id) = profile_id {
                let _ = tx.execute(
                    "UPDATE filament_profiles SET remaining_g = COALESCE(remaining_g, roll_weight_g) + ?1,
                     status = CASE WHEN status='used_up' THEN 'active' ELSE status END WHERE id=?2",
                    params![grams, profile_id],
                );
            }
        }
        tx.execute("DELETE FROM filament_stock_usage WHERE print_id=?1", [print_id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn list_stock_usage(&self, print_id: i64) -> Vec<(String, Option<i64>, f64)> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare("SELECT usage_key, profile_id, grams FROM filament_stock_usage WHERE print_id=?1") {
            if let Ok(rows) = stmt.query_map([print_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    // -- custom costs -------------------------------------------------
    pub fn list_custom_costs(&self) -> Vec<CustomCost> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT c.*, COALESCE(p.name,'') AS print_name, COALESCE(pr.name,'') AS project_name
             FROM custom_costs c
             LEFT JOIN prints p ON p.id=c.print_id
             LEFT JOIN projects pr ON pr.id=c.project_id
             ORDER BY c.cost_date DESC, c.id DESC",
        ) {
            if let Ok(rows) = stmt.query_map([], row_to_custom_cost) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn get_custom_cost(&self, id: i64) -> Option<CustomCost> {
        self.conn
            .query_row(
                "SELECT c.*, COALESCE(p.name,'') AS print_name, COALESCE(pr.name,'') AS project_name
                 FROM custom_costs c LEFT JOIN prints p ON p.id=c.print_id
                 LEFT JOIN projects pr ON pr.id=c.project_id WHERE c.id=?1",
                [id],
                row_to_custom_cost,
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn save_custom_cost(&self, cost: &CustomCost) -> DbResult<i64> {
        if cost.name.trim().is_empty() {
            return Err("Give the cost item a name.".to_string());
        }
        let stamp = format::now_iso();
        let date = if cost.cost_date.trim().is_empty() { format::today_iso() } else { cost.cost_date.clone() };
        let id = if let Some(id) = cost.id {
            self.conn
                .execute(
                    "UPDATE custom_costs SET name=?, description=?, amount_cents=?, cost_date=?, print_id=?, project_id=?, updated_at=? WHERE id=?",
                    params![cost.name.trim(), cost.description, cost.amount_cents.max(0), date, cost.print_id, cost.project_id, stamp, id],
                )
                .map_err(|e| e.to_string())?;
            id
        } else {
            self.conn
                .execute(
                    "INSERT INTO custom_costs(name, description, amount_cents, cost_date, print_id, project_id, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?)",
                    params![cost.name.trim(), cost.description, cost.amount_cents.max(0), date, cost.print_id, cost.project_id, stamp, stamp],
                )
                .map_err(|e| e.to_string())?;
            self.conn.last_insert_rowid()
        };
        self.refresh_print_custom_cost(cost.print_id)?;
        if let Some(old) = cost.id {
            let _ = old;
        }
        Ok(id)
    }

    pub fn delete_custom_cost(&self, id: i64) -> DbResult<()> {
        let print_id: Option<i64> = self
            .conn
            .query_row("SELECT print_id FROM custom_costs WHERE id=?1", [id], |row| row.get(0))
            .optional()
            .ok()
            .flatten();
        self.conn
            .execute("DELETE FROM custom_costs WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        self.refresh_print_custom_cost(print_id)?;
        Ok(())
    }

    pub fn refresh_print_custom_cost(&self, print_id: Option<i64>) -> DbResult<()> {
        if let Some(print_id) = print_id {
            let total: i64 = self
                .conn
                .query_row(
                    "SELECT COALESCE(SUM(amount_cents),0) FROM custom_costs WHERE print_id=?1",
                    [print_id],
                    |row| row.get(0),
                )
                .unwrap_or(0);
            let invoice_id: Option<Option<i64>> = self
                .conn
                .query_row("SELECT invoice_id FROM prints WHERE id=?1", [print_id], |row| row.get(0))
                .optional()
                .unwrap_or(None);
            if invoice_id.flatten().is_none() {
                self.conn
                    .execute(
                        "UPDATE prints SET custom_cost_cents=?, total_cost_cents=MAX(0, total_cost_cents - COALESCE(custom_cost_cents,0) + ?), updated_at=? WHERE id=?",
                        params![total, total, format::now_iso(), print_id],
                    )
                    .map_err(|e| e.to_string())?;
            } else {
                self.conn
                    .execute("UPDATE prints SET custom_cost_cents=? WHERE id=?", params![total, print_id])
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn custom_costs_total_cents(&self) -> i64 {
        self.conn
            .query_row("SELECT COALESCE(SUM(amount_cents),0) FROM custom_costs", [], |row| row.get(0))
            .unwrap_or(0)
    }

    // -- clients ------------------------------------------------------
    pub fn list_clients(&self, include_archived: bool, search: &str) -> Vec<Client> {
        let mut out = Vec::new();
        let like = format!("%{}%", search.trim());
        let sql = format!(
            "SELECT c.*,
                (SELECT COUNT(*) FROM orders o WHERE o.client_id=c.id) AS order_count,
                (SELECT COUNT(*) FROM quotes q WHERE q.client_id=c.id) AS quote_count,
                (SELECT COUNT(*) FROM invoices i WHERE i.client_id=c.id) AS invoice_count,
                (SELECT COALESCE(SUM(i.total_cents + CASE WHEN i.vat_inclusive=0 THEN ROUND(i.total_cents * i.vat_rate_bp / 10000.0) ELSE 0 END),0) FROM invoices i WHERE i.client_id=c.id) AS revenue_cents
             FROM clients c
             WHERE (?1=1 OR c.archived=0) AND (?2='' OR c.name LIKE ?3 OR c.contact_person LIKE ?3 OR c.email LIKE ?3 OR c.city LIKE ?3)
             ORDER BY c.archived, c.name COLLATE NOCASE, c.id"
        );
        if let Ok(mut stmt) = self.conn.prepare(&sql) {
            if let Ok(rows) = stmt.query_map(params![if include_archived { 1 } else { 0 }, search.trim(), like], row_to_client) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn get_client(&self, id: i64) -> Option<Client> {
        self.conn
            .query_row(
                "SELECT c.*, (SELECT COUNT(*) FROM orders o WHERE o.client_id=c.id) AS order_count,
                 (SELECT COUNT(*) FROM quotes q WHERE q.client_id=c.id) AS quote_count,
                 (SELECT COUNT(*) FROM invoices i WHERE i.client_id=c.id) AS invoice_count,
                 (SELECT COALESCE(SUM(i.total_cents),0) FROM invoices i WHERE i.client_id=c.id) AS revenue_cents
                 FROM clients c WHERE c.id=?1",
                [id],
                row_to_client,
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn save_client(&self, client: &Client) -> DbResult<i64> {
        if client.name.trim().is_empty() {
            return Err("Give the client a name.".to_string());
        }
        let stamp = format::now_iso();
        if let Some(id) = client.id {
            self.conn
                .execute(
                    "UPDATE clients SET name=?, contact_person=?, email=?, phone=?, address=?, postal_code=?, city=?, country=?, vat_number=?, notes=?, archived=?, updated_at=? WHERE id=?",
                    params![
                        client.name.trim(), client.contact_person, client.email, client.phone, client.address,
                        client.postal_code, client.city, client.country, client.vat_number, client.notes,
                        if client.archived { 1 } else { 0 }, stamp, id
                    ],
                )
                .map_err(|e| e.to_string())?;
            Ok(id)
        } else {
            self.conn
                .execute(
                    "INSERT INTO clients(name, contact_person, email, phone, address, postal_code, city, country, vat_number, notes, archived, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
                    params![
                        client.name.trim(), client.contact_person, client.email, client.phone, client.address,
                        client.postal_code, client.city, client.country, client.vat_number, client.notes,
                        if client.archived { 1 } else { 0 }, stamp, stamp
                    ],
                )
                .map_err(|e| e.to_string())?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    pub fn set_client_archived(&self, id: i64, archived: bool) -> DbResult<()> {
        self.conn
            .execute("UPDATE clients SET archived=?, updated_at=? WHERE id=?", params![if archived { 1 } else { 0 }, format::now_iso(), id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Number of quotes, orders and statements linked to this client.
    pub fn client_links(&self, id: i64) -> (i64, i64, i64) {
        let count = |table: &str| -> i64 {
            self.conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM {table} WHERE client_id=?1"),
                    [id],
                    |row| row.get(0),
                )
                .unwrap_or(0)
        };
        (count("quotes"), count("orders"), count("invoices"))
    }

    /// Remove a client only when nothing refers to it. Linked clients must be
    /// archived so historical quotes, orders and statements stay intact.
    pub fn delete_client(&self, id: i64) -> DbResult<()> {
        let (quotes, orders, invoices) = self.client_links(id);
        if quotes + orders + invoices > 0 {
            return Err("This client is linked to quotes, orders or statements. Archive the client instead.".to_string());
        }
        self.conn
            .execute("DELETE FROM clients WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn client_invoices(&self, id: i64) -> Vec<Invoice> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self
            .conn
            .prepare("SELECT * FROM invoices WHERE client_id=?1 ORDER BY created_at DESC, id DESC")
        {
            if let Ok(rows) = stmt.query_map([id], row_to_invoice_full) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    // -- quotes -------------------------------------------------------
    pub fn list_quotes(&self) -> Vec<Quote> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT q.*, COALESCE(c.name,'') AS client_name FROM quotes q LEFT JOIN clients c ON c.id=q.client_id ORDER BY q.created_at DESC, q.id DESC",
        ) {
            if let Ok(rows) = stmt.query_map([], row_to_quote) {
                out = rows.flatten().collect();
            }
        }
        for quote in out.iter_mut() {
            if let Some(id) = quote.id {
                quote.items = self.quote_items(id);
            }
        }
        out
    }

    pub fn get_quote(&self, id: i64) -> Option<Quote> {
        let mut quote = self
            .conn
            .query_row(
                "SELECT q.*, COALESCE(c.name,'') AS client_name FROM quotes q LEFT JOIN clients c ON c.id=q.client_id WHERE q.id=?1",
                [id],
                row_to_quote,
            )
            .optional()
            .ok()
            .flatten()?;
        quote.items = self.quote_items(id);
        Some(quote)
    }

    pub fn quote_items(&self, id: i64) -> Vec<QuoteItem> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare("SELECT * FROM quote_items WHERE quote_id=?1 ORDER BY position, id") {
            if let Ok(rows) = stmt.query_map([id], row_to_quote_item) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn next_document_number(&self, prefix: &str) -> DbResult<String> {
        let year = chrono::Local::now().year();
        let prefix = crate::format::normalize_prefix(prefix);
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let last: i64 = tx
            .query_row(
                "SELECT last_number FROM document_counters WHERE prefix=?1 AND year=?2",
                params![prefix, year],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or(0);
        let next = last + 1;
        tx.execute(
            "INSERT INTO document_counters(prefix, year, last_number) VALUES (?,?,?)
             ON CONFLICT(prefix, year) DO UPDATE SET last_number=excluded.last_number",
            params![prefix, year, next],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(format!("{prefix}-{year}-{next:03}"))
    }

    pub fn save_quote(&self, quote: &Quote) -> DbResult<i64> {
        if quote.title.trim().is_empty() {
            return Err("Give the quote a title.".to_string());
        }
        if quote.items.is_empty() {
            return Err("Add at least one line to the quote.".to_string());
        }
        let stamp = format::now_iso();
        let subtotal: i64 = quote.items.iter().map(|i| i.line_total_cents()).sum();
        let number = if quote.quote_number.trim().is_empty() {
            self.next_document_number("QTE")?
        } else {
            quote.quote_number.clone()
        };
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let id = if let Some(id) = quote.id {
            tx.execute(
                "UPDATE quotes SET client_id=?, title=?, status=?, quote_date=?, valid_until=?, notes=?, vat_rate_bp=?, vat_inclusive=?, subtotal_cents=?, total_cents=?, pdf_path=?, updated_at=? WHERE id=?",
                params![
                    quote.client_id, quote.title.trim(), quote.status, quote.quote_date, quote.valid_until, quote.notes,
                    quote.vat_rate_bp.max(0), if quote.vat_inclusive { 1 } else { 0 }, subtotal, subtotal, quote.pdf_path, stamp, id
                ],
            ).map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM quote_items WHERE quote_id=?1", [id]).map_err(|e| e.to_string())?;
            id
        } else {
            tx.execute(
                "INSERT INTO quotes(quote_number, client_id, title, status, quote_date, valid_until, notes, vat_rate_bp, vat_inclusive, subtotal_cents, total_cents, pdf_path, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                params![
                    number, quote.client_id, quote.title.trim(), quote.status, quote.quote_date, quote.valid_until, quote.notes,
                    quote.vat_rate_bp.max(0), if quote.vat_inclusive { 1 } else { 0 }, subtotal, subtotal, quote.pdf_path, stamp, stamp
                ],
            ).map_err(|e| e.to_string())?;
            tx.last_insert_rowid()
        };
        insert_quote_items(&tx, id, &quote.items)?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(id)
    }

    pub fn delete_quote(&self, id: i64) -> DbResult<()> {
        self.conn
            .execute("DELETE FROM quotes WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn convert_quote_to_order(&self, quote_id: i64) -> DbResult<i64> {
        let quote = self.get_quote(quote_id).ok_or_else(|| "The quote no longer exists.".to_string())?;
        if let Some(order_id) = quote.order_id {
            if self.get_order(order_id).is_some() {
                return Ok(order_id);
            }
        }
        let number = self.next_document_number("ORD")?;
        let stamp = format::now_iso();
        let cost: i64 = quote.items.iter().map(|i| i.cost_cents * i.quantity.max(1)).sum();
        let subtotal: i64 = quote.items.iter().map(|i| i.line_total_cents()).sum();
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO orders(order_number, client_id, quote_id, title, status, order_date, deadline, notes, vat_rate_bp, vat_inclusive, total_cents, cost_cents, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                number, quote.client_id, Some(quote_id), quote.title, "new", format::today_iso(), "", quote.notes,
                quote.vat_rate_bp, if quote.vat_inclusive { 1 } else { 0 }, subtotal, cost, stamp, stamp
            ],
        ).map_err(|e| e.to_string())?;
        let order_id = tx.last_insert_rowid();
        for (index, item) in quote.items.iter().enumerate() {
            tx.execute(
                "INSERT INTO order_items(order_id, position, description, quantity, unit, unit_price_cents, cost_cents, print_id) VALUES (?,?,?,?,?,?,?,?)",
                params![order_id, index as i64 + 1, item.description, item.quantity, format::normalize_unit(&item.unit), item.unit_price_cents, item.cost_cents, item.print_id],
            ).map_err(|e| e.to_string())?;
        }
        tx.execute("UPDATE quotes SET status='accepted', order_id=?, updated_at=? WHERE id=?", params![order_id, stamp, quote_id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(order_id)
    }

    pub fn set_quote_status(&self, id: i64, status: &str) -> DbResult<()> {
        self.conn
            .execute("UPDATE quotes SET status=?, updated_at=? WHERE id=?", params![status, format::now_iso(), id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // -- orders -------------------------------------------------------
    pub fn list_orders(&self) -> Vec<Order> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT o.*, COALESCE(c.name,'') AS client_name, COALESCE(i.document_number,'') AS invoice_number
             FROM orders o LEFT JOIN clients c ON c.id=o.client_id LEFT JOIN invoices i ON i.id=o.invoice_id
             ORDER BY o.created_at DESC, o.id DESC",
        ) {
            if let Ok(rows) = stmt.query_map([], row_to_order) {
                out = rows.flatten().collect();
            }
        }
        for order in out.iter_mut() {
            if let Some(id) = order.id {
                order.items = self.order_items(id);
            }
        }
        out
    }

    pub fn get_order(&self, id: i64) -> Option<Order> {
        let mut order = self
            .conn
            .query_row(
                "SELECT o.*, COALESCE(c.name,'') AS client_name, COALESCE(i.document_number,'') AS invoice_number
                 FROM orders o LEFT JOIN clients c ON c.id=o.client_id LEFT JOIN invoices i ON i.id=o.invoice_id WHERE o.id=?1",
                [id],
                row_to_order,
            )
            .optional()
            .ok()
            .flatten()?;
        order.items = self.order_items(id);
        Some(order)
    }

    pub fn order_items(&self, id: i64) -> Vec<OrderItem> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare("SELECT * FROM order_items WHERE order_id=?1 ORDER BY position, id") {
            if let Ok(rows) = stmt.query_map([id], row_to_order_item) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn save_order(&self, order: &Order) -> DbResult<i64> {
        if order.title.trim().is_empty() {
            return Err("Give the order a title.".to_string());
        }
        let stamp = format::now_iso();
        let total: i64 = order.items.iter().map(|i| i.line_total_cents()).sum();
        let cost: i64 = order.items.iter().map(|i| i.cost_cents * i.quantity.max(1)).sum();
        let number = if order.order_number.trim().is_empty() {
            self.next_document_number("ORD")?
        } else {
            order.order_number.clone()
        };
        let tx = self.conn.unchecked_transaction().map_err(|e| e.to_string())?;
        let id = if let Some(id) = order.id {
            tx.execute(
                "UPDATE orders SET client_id=?, title=?, status=?, order_date=?, deadline=?, notes=?, vat_rate_bp=?, vat_inclusive=?, total_cents=?, cost_cents=?, updated_at=? WHERE id=?",
                params![
                    order.client_id, order.title.trim(), order.status, order.order_date, order.deadline, order.notes,
                    order.vat_rate_bp.max(0), if order.vat_inclusive { 1 } else { 0 }, total, cost, stamp, id
                ],
            ).map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM order_items WHERE order_id=?1", [id]).map_err(|e| e.to_string())?;
            id
        } else {
            tx.execute(
                "INSERT INTO orders(order_number, client_id, quote_id, title, status, order_date, deadline, notes, vat_rate_bp, vat_inclusive, total_cents, cost_cents, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                params![
                    number, order.client_id, order.quote_id, order.title.trim(), order.status, order.order_date, order.deadline, order.notes,
                    order.vat_rate_bp.max(0), if order.vat_inclusive { 1 } else { 0 }, total, cost, stamp, stamp
                ],
            ).map_err(|e| e.to_string())?;
            tx.last_insert_rowid()
        };
        insert_order_items(&tx, id, &order.items)?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(id)
    }

    pub fn delete_order(&self, id: i64) -> DbResult<()> {
        self.conn
            .execute("DELETE FROM orders WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_order_status(&self, id: i64, status: &str) -> DbResult<()> {
        self.conn
            .execute("UPDATE orders SET status=?, updated_at=? WHERE id=?", params![status, format::now_iso(), id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn link_order_invoice(&self, order_id: i64, invoice_id: i64) -> DbResult<()> {
        self.conn
            .execute(
                "UPDATE orders SET invoice_id=?, status='invoiced', updated_at=? WHERE id=?",
                params![invoice_id, format::now_iso(), order_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // -- reports and analytics ---------------------------------------
    /// Totals of a period. Electricity only counts for prints whose total
    /// includes it, so the parts never add up to more than the total.
    pub fn period_summary(&self, from: &str, to: &str) -> PeriodSummary {
        let mut summary = PeriodSummary::default();
        if let Ok((
            prints,
            grams,
            material,
            energy,
            machine,
            extra,
            custom,
            total,
            time,
            kwh,
        )) = self.conn.query_row(
            "SELECT COALESCE(SUM(p.quantity),0),
                    COALESCE((SELECT SUM(pf.grams * p2.quantity) FROM print_filaments pf JOIN prints p2 ON p2.id=pf.print_id WHERE substr(p2.imported_at,1,10) >= ?1 AND substr(p2.imported_at,1,10) <= ?2),0),
                    COALESCE(SUM(p.material_cost_cents * p.quantity),0),
                    COALESCE(SUM(CASE WHEN p.total_cost_cents - p.material_cost_cents - COALESCE(p.custom_cost_cents,0) - p.energy_cost_cents
                                      IN (0, p.machine_cost_cents, p.extra_cost_cents, p.machine_cost_cents + p.extra_cost_cents)
                                 THEN p.energy_cost_cents ELSE 0 END * p.quantity),0),
                    COALESCE(SUM(p.machine_cost_cents * p.quantity),0),
                    COALESCE(SUM(p.extra_cost_cents * p.quantity),0),
                    COALESCE(SUM(COALESCE(p.custom_cost_cents,0) * p.quantity),0),
                    COALESCE(SUM(p.total_cost_cents * p.quantity),0),
                    COALESCE(SUM(p.print_time_seconds * p.quantity),0),
                    COALESCE(SUM(p.energy_kwh * p.quantity),0)
             FROM prints p
             WHERE substr(p.imported_at,1,10) >= ?1 AND substr(p.imported_at,1,10) <= ?2",
            params![from, to],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, f64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, f64>(9)?,
                ))
            },
        ) {
            summary.print_count = prints;
            summary.grams = grams;
            summary.material_cents = material;
            summary.energy_cents = energy;
            summary.machine_cents = machine;
            summary.extra_cents = extra;
            summary.custom_cents = custom;
            summary.total_cents = total;
            summary.time_seconds = time;
            summary.energy_kwh = kwh;
        }
        summary
    }

    pub fn monthly_summaries(&self, year: i32) -> Vec<(String, PeriodSummary)> {
        let mut out = Vec::new();
        for month in 1..=12u32 {
            let from = format!("{year:04}-{month:02}-01");
            let next = if month == 12 {
                format!("{:04}-01-01", year + 1)
            } else {
                format!("{year:04}-{:02}-01", month + 1)
            };
            let to_date = chrono::NaiveDate::parse_from_str(&format!("{next}T00:00:00"), "%Y-%m-%dT%H:%M:%S")
                .ok()
                .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(year, month, 28).unwrap())
                .pred_opt()
                .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(year, month, 28).unwrap());
            let to = format!("{:04}-{:02}-{:02}", to_date.year(), to_date.month(), to_date.day());
            out.push((format!("{year:04}-{month:02}"), self.period_summary(&from, &to)));
        }
        out
    }

    /// The last `count` months, the current one included.
    pub fn recent_months(&self, count: u32) -> Vec<(String, PeriodSummary)> {
        let today = chrono::Local::now().date_naive();
        (0..count)
            .rev()
            .filter_map(|back| today.with_day(1)?.checked_sub_months(chrono::Months::new(back)))
            .map(|date| {
                let key = date.format("%Y-%m").to_string();
                let summary = self.period_summary(&format!("{key}-01"), &format!("{key}-31"));
                (key, summary)
            })
            .collect()
    }

    /// Prints and costs per project, most expensive first. Prints without a
    /// project have an empty name.
    pub fn costs_by_project(&self, from: &str, to: &str) -> Vec<(String, i64, i64)> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT COALESCE(pr.name,''), COALESCE(SUM(p.quantity),0), COALESCE(SUM(p.total_cost_cents * p.quantity),0)
             FROM prints p LEFT JOIN projects pr ON pr.id=p.project_id
             WHERE substr(p.imported_at,1,10) >= ?1 AND substr(p.imported_at,1,10) <= ?2
             GROUP BY COALESCE(pr.name,'') ORDER BY 3 DESC",
        ) else {
            return Vec::new();
        };
        let rows = stmt.query_map(params![from, to], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)));
        rows.map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    /// Prints and costs per day, only for days with prints.
    pub fn prints_per_day(&self, from: &str, to: &str) -> std::collections::BTreeMap<String, (i64, i64)> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT substr(imported_at,1,10), COALESCE(SUM(quantity),0), COALESCE(SUM(total_cost_cents * quantity),0)
             FROM prints WHERE substr(imported_at,1,10) >= ?1 AND substr(imported_at,1,10) <= ?2 GROUP BY 1",
        ) else {
            return Default::default();
        };
        let rows = stmt.query_map(params![from, to], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))));
        rows.map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    pub fn year_invoice_count(&self, year: i32) -> i64 {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM invoices WHERE substr(created_at,1,4)=?1",
                [year.to_string()],
                |row| row.get(0),
            )
            .unwrap_or(0)
    }

    pub fn saw_single_year(&self, year: i32) -> i64 {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM prints WHERE substr(imported_at,1,4)=?1",
                [year.to_string()],
                |row| row.get(0),
            )
            .unwrap_or(0)
    }

    pub fn printer_usage(&self) -> Vec<PrinterUsage> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT COALESCE(pr.name, NULLIF(p.printer_model,''), 'Unassigned') AS printer_name,
                    COALESCE(SUM(p.quantity),0),
                    COALESCE(SUM(p.print_time_seconds * p.quantity),0),
                    COALESCE(SUM(p.energy_kwh * p.quantity),0),
                    COALESCE(SUM(p.energy_cost_cents * p.quantity),0),
                    COALESCE(SUM(p.material_cost_cents * p.quantity),0),
                    COALESCE(SUM(p.total_cost_cents * p.quantity),0)
             FROM prints p LEFT JOIN printers pr ON pr.id=p.printer_id
             GROUP BY COALESCE(pr.name, NULLIF(p.printer_model,''), 'Unassigned')
             ORDER BY 7 DESC",
        ) {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok(PrinterUsage {
                    printer_name: row.get(0)?,
                    print_count: row.get(1)?,
                    time_seconds: row.get(2)?,
                    energy_kwh: row.get(3)?,
                    energy_cents: row.get(4)?,
                    material_cents: row.get(5)?,
                    total_cents: row.get(6)?,
                })
            }) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    pub fn printer_prints(&self, printer_id: i64, limit: i64) -> Vec<PrintJob> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT p.*, pr.name AS project_name, i.document_number AS invoice_number,
                    (SELECT GROUP_CONCAT(DISTINCT pf.filament_type) FROM print_filaments pf WHERE pf.print_id=p.id) AS materials,
                    (SELECT COALESCE(SUM(pf.grams),0) FROM print_filaments pf WHERE pf.print_id=p.id) AS total_grams
             FROM prints p LEFT JOIN projects pr ON pr.id=p.project_id LEFT JOIN invoices i ON i.id=p.invoice_id
             WHERE p.printer_id=?1 ORDER BY p.imported_at DESC, p.id DESC LIMIT ?2",
        ) {
            if let Ok(rows) = stmt.query_map(params![printer_id, limit.max(1)], row_to_print_public) {
                out = rows.flatten().collect();
            }
        }
        out
    }

    // -- finance reports ---------------------------------------------
    pub fn finance_summary(&self, from: &str, to: &str) -> (i64, i64, i64, i64, i64, i64) {
        // (invoiced excl VAT, revenue incl VAT, outstanding, paid, costs, profit excl VAT)
        let mut invoiced_excl = 0i64;
        let mut invoiced_incl = 0i64;
        let mut outstanding = 0i64;
        let mut paid = 0i64;
        let mut costs = 0i64;
        if let Ok(mut stmt) = self
            .conn
            .prepare("SELECT * FROM invoices WHERE substr(created_at,1,10) >= ?1 AND substr(created_at,1,10) <= ?2")
        {
            if let Ok(rows) = stmt.query_map(params![from, to], row_to_invoice_public) {
                for invoice in rows.flatten() {
                    if invoice.payment_status == "cancelled" {
                        continue;
                    }
                    let (excl, _, incl) = invoice.vat_breakdown();
                    invoiced_excl += excl;
                    invoiced_incl += incl;
                    paid += invoice.amount_paid_cents.max(0).min(incl);
                    outstanding += invoice.outstanding_cents();
                    if let Some(order_id) = invoice.order_id {
                        if let Some(order) = self.get_order(order_id) {
                            costs += order.cost_cents;
                            continue;
                        }
                    }
                    costs += invoice.material_cost_cents
                        + invoice.energy_cost_cents
                        + invoice.machine_cost_cents
                        + invoice.extra_cost_cents;
                }
            }
        }
        (invoiced_excl, invoiced_incl, outstanding, paid, costs, invoiced_excl - costs)
    }

    pub fn update_invoice_payment(&self, invoice: &Invoice, _items: &[InvoiceItem], _pdf_path: &str) -> DbResult<()> {
        let Some(id) = invoice.id else {
            return Err("De afrekening heeft geen id.".to_string());
        };
        self.conn
            .execute(
                "UPDATE invoices SET payment_status=?, amount_paid_cents=?, due_date=?, paid_date=?, updated_at=? WHERE id=?",
                params![
                    if invoice.payment_status.is_empty() { "open" } else { invoice.payment_status.as_str() },
                    invoice.amount_paid_cents.max(0),
                    invoice.due_date,
                    invoice.paid_date,
                    format::now_iso(),
                    id
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn invoice_with_client(&self, client_id: i64) -> bool {
        self.conn
            .query_row("SELECT 1 FROM invoices WHERE client_id=?1 LIMIT 1", [client_id], |row| row.get::<_, i64>(0))
            .optional()
            .ok()
            .flatten()
            .is_some()
    }
}

fn insert_quote_items(tx: &rusqlite::Transaction<'_>, quote_id: i64, items: &[QuoteItem]) -> DbResult<()> {
    for (index, item) in items.iter().enumerate() {
        tx.execute(
            "INSERT INTO quote_items(quote_id, position, description, quantity, unit, unit_price_cents, cost_cents, print_id) VALUES (?,?,?,?,?,?,?,?)",
            params![quote_id, index as i64 + 1, item.description, item.quantity.max(1), format::normalize_unit(&item.unit), item.unit_price_cents, item.cost_cents, item.print_id],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn insert_order_items(tx: &rusqlite::Transaction<'_>, order_id: i64, items: &[OrderItem]) -> DbResult<()> {
    for (index, item) in items.iter().enumerate() {
        tx.execute(
            "INSERT INTO order_items(order_id, position, description, quantity, unit, unit_price_cents, cost_cents, print_id) VALUES (?,?,?,?,?,?,?,?)",
            params![order_id, index as i64 + 1, item.description, item.quantity.max(1), format::normalize_unit(&item.unit), item.unit_price_cents, item.cost_cents, item.print_id],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn row_to_energy(row: &Row<'_>) -> rusqlite::Result<ElectricityProfile> {
    Ok(ElectricityProfile {
        id: row.get("id")?,
        name: row.get("name")?,
        price_cents_per_kwh: row.get("price_cents_per_kwh")?,
        is_default: row.get::<_, i64>("is_default").unwrap_or(0) != 0,
        archived: row.get::<_, i64>("archived").unwrap_or(0) != 0,
        notes: row.get("notes").unwrap_or_default(),
    })
}

fn row_to_printer(row: &Row<'_>) -> rusqlite::Result<Printer> {
    Ok(Printer {
        id: row.get("id")?,
        name: row.get("name")?,
        brand: row.get("brand").unwrap_or_default(),
        model: row.get("model").unwrap_or_default(),
        max_power_watts: row.get("max_power_watts").unwrap_or(0),
        electricity_profile_id: row.get("electricity_profile_id").ok(),
        machine_rate_cents_per_hour: row.get("machine_rate_cents_per_hour").unwrap_or(0),
        active: row.get::<_, i64>("active").unwrap_or(1) != 0,
        notes: row.get("notes").unwrap_or_default(),
    })
}

fn row_to_purchase(row: &Row<'_>) -> rusqlite::Result<FilamentPurchase> {
    Ok(FilamentPurchase {
        id: row.get("id")?,
        profile_id: row.get("profile_id").ok(),
        purchase_date: row.get("purchase_date").unwrap_or_default(),
        brand: row.get("brand").unwrap_or_default(),
        name: row.get("name").unwrap_or_default(),
        material: row.get("material").unwrap_or_default(),
        color_hex: row.get("color_hex").unwrap_or_default(),
        price_cents: row.get("price_cents").unwrap_or(0),
        quantity_g: row.get("quantity_g").unwrap_or(0.0),
        rolls: row.get("rolls").unwrap_or(1),
        created_at: row.get("created_at").unwrap_or_default(),
    })
}

fn row_to_custom_cost(row: &Row<'_>) -> rusqlite::Result<CustomCost> {
    Ok(CustomCost {
        id: row.get("id")?,
        name: row.get("name")?,
        description: row.get("description").unwrap_or_default(),
        amount_cents: row.get("amount_cents").unwrap_or(0),
        cost_date: row.get("cost_date").unwrap_or_default(),
        print_id: row.get("print_id").ok(),
        project_id: row.get("project_id").ok(),
        print_name: row.get("print_name").unwrap_or_default(),
        project_name: row.get("project_name").unwrap_or_default(),
        created_at: row.get("created_at").unwrap_or_default(),
    })
}

fn row_to_client(row: &Row<'_>) -> rusqlite::Result<Client> {
    Ok(Client {
        id: row.get("id")?,
        name: row.get("name")?,
        contact_person: row.get("contact_person").unwrap_or_default(),
        email: row.get("email").unwrap_or_default(),
        phone: row.get("phone").unwrap_or_default(),
        address: row.get("address").unwrap_or_default(),
        postal_code: row.get("postal_code").unwrap_or_default(),
        city: row.get("city").unwrap_or_default(),
        country: row.get("country").unwrap_or_default(),
        vat_number: row.get("vat_number").unwrap_or_default(),
        notes: row.get("notes").unwrap_or_default(),
        archived: row.get::<_, i64>("archived").unwrap_or(0) != 0,
        created_at: row.get("created_at").unwrap_or_default(),
        updated_at: row.get("updated_at").unwrap_or_default(),
        order_count: row.get::<_, Option<i64>>("order_count").ok().flatten().unwrap_or(0),
        quote_count: row.get::<_, Option<i64>>("quote_count").ok().flatten().unwrap_or(0),
        invoice_count: row.get::<_, Option<i64>>("invoice_count").ok().flatten().unwrap_or(0),
        revenue_cents: row.get::<_, Option<i64>>("revenue_cents").ok().flatten().unwrap_or(0),
    })
}

fn row_to_quote(row: &Row<'_>) -> rusqlite::Result<Quote> {
    Ok(Quote {
        id: row.get("id")?,
        quote_number: row.get("quote_number")?,
        client_id: row.get("client_id").ok(),
        title: row.get("title").unwrap_or_default(),
        status: row.get("status").unwrap_or_else(|_| "draft".to_string()),
        quote_date: row.get("quote_date").unwrap_or_default(),
        valid_until: row.get("valid_until").unwrap_or_default(),
        notes: row.get("notes").unwrap_or_default(),
        vat_rate_bp: row.get("vat_rate_bp").unwrap_or(0),
        vat_inclusive: row.get::<_, i64>("vat_inclusive").unwrap_or(0) != 0,
        subtotal_cents: row.get("subtotal_cents").unwrap_or(0),
        total_cents: row.get("total_cents").unwrap_or(0),
        order_id: row.get("order_id").ok(),
        pdf_path: row.get("pdf_path").unwrap_or_default(),
        created_at: row.get("created_at").unwrap_or_default(),
        updated_at: row.get("updated_at").unwrap_or_default(),
        client_name: row.get("client_name").unwrap_or_default(),
        items: Vec::new(),
    })
}

fn row_to_quote_item(row: &Row<'_>) -> rusqlite::Result<QuoteItem> {
    let unit: String = row.get("unit").unwrap_or_else(|_| "piece".to_string());
    Ok(QuoteItem {
        id: row.get("id")?,
        quote_id: row.get("quote_id").ok(),
        position: row.get("position").unwrap_or(1),
        description: row.get("description").unwrap_or_default(),
        quantity: row.get::<_, i64>("quantity").unwrap_or(1).max(1),
        unit: format::normalize_unit(&unit).to_string(),
        unit_price_cents: row.get("unit_price_cents").unwrap_or(0),
        cost_cents: row.get("cost_cents").unwrap_or(0),
        print_id: row.get("print_id").ok(),
    })
}

fn row_to_order(row: &Row<'_>) -> rusqlite::Result<Order> {
    Ok(Order {
        id: row.get("id")?,
        order_number: row.get("order_number")?,
        client_id: row.get("client_id").ok(),
        quote_id: row.get("quote_id").ok(),
        title: row.get("title").unwrap_or_default(),
        status: row.get("status").unwrap_or_else(|_| "new".to_string()),
        order_date: row.get("order_date").unwrap_or_default(),
        deadline: row.get("deadline").unwrap_or_default(),
        notes: row.get("notes").unwrap_or_default(),
        vat_rate_bp: row.get("vat_rate_bp").unwrap_or(0),
        vat_inclusive: row.get::<_, i64>("vat_inclusive").unwrap_or(0) != 0,
        total_cents: row.get("total_cents").unwrap_or(0),
        cost_cents: row.get("cost_cents").unwrap_or(0),
        invoice_id: row.get("invoice_id").ok(),
        created_at: row.get("created_at").unwrap_or_default(),
        updated_at: row.get("updated_at").unwrap_or_default(),
        client_name: row.get("client_name").unwrap_or_default(),
        invoice_number: row.get("invoice_number").unwrap_or_default(),
        items: Vec::new(),
    })
}

fn row_to_order_item(row: &Row<'_>) -> rusqlite::Result<OrderItem> {
    let unit: String = row.get("unit").unwrap_or_else(|_| "piece".to_string());
    Ok(OrderItem {
        id: row.get("id")?,
        order_id: row.get("order_id").ok(),
        position: row.get("position").unwrap_or(1),
        description: row.get("description").unwrap_or_default(),
        quantity: row.get::<_, i64>("quantity").unwrap_or(1).max(1),
        unit: format::normalize_unit(&unit).to_string(),
        unit_price_cents: row.get("unit_price_cents").unwrap_or(0),
        cost_cents: row.get("cost_cents").unwrap_or(0),
        print_id: row.get("print_id").ok(),
    })
}

// These helpers read invoices in db_more because db.rs keeps its row reader
// private. They mirror the fields used by finance and client history.
fn row_to_invoice_full(row: &Row<'_>) -> rusqlite::Result<Invoice> {
    row_to_invoice_public(row)
}

pub(crate) fn row_to_invoice_public(row: &Row<'_>) -> rusqlite::Result<Invoice> {
    Ok(Invoice {
        id: row.get("id")?,
        document_number: row.get("document_number")?,
        invoice_type: row.get("invoice_type")?,
        pdf_layout: row.get::<_, Option<String>>("pdf_layout").ok().flatten().unwrap_or_else(|| "multi_page".to_string()),
        created_at: row.get("created_at")?,
        user_name: row.get("user_name")?,
        school: row.get("school")?,
        class_name: row.get("class_name")?,
        customer_type: row.get::<_, Option<String>>("customer_type").ok().flatten().unwrap_or_default(),
        customer_company_name: row.get::<_, Option<String>>("customer_company_name").ok().flatten().unwrap_or_default(),
        customer_first_name: row.get::<_, Option<String>>("customer_first_name").ok().flatten().unwrap_or_default(),
        customer_last_name: row.get::<_, Option<String>>("customer_last_name").ok().flatten().unwrap_or_default(),
        customer_address: row.get::<_, Option<String>>("customer_address").ok().flatten().unwrap_or_default(),
        customer_postal_code: row.get::<_, Option<String>>("customer_postal_code").ok().flatten().unwrap_or_default(),
        customer_city: row.get::<_, Option<String>>("customer_city").ok().flatten().unwrap_or_default(),
        customer_country: row.get::<_, Option<String>>("customer_country").ok().flatten().unwrap_or_default(),
        project_id: row.get("project_id").ok(),
        project_name: row.get("project_name")?,
        print_count: row.get("print_count")?,
        total_grams: row.get("total_grams")?,
        total_time_seconds: row.get("total_time_seconds")?,
        material_cost_cents: row.get("material_cost_cents")?,
        energy_cost_cents: row.get("energy_cost_cents")?,
        machine_cost_cents: row.get("machine_cost_cents")?,
        extra_cost_cents: row.get("extra_cost_cents")?,
        total_cents: row.get("total_cents")?,
        pdf_path: row.get("pdf_path")?,
        notes: row.get("notes")?,
        status: row.get::<_, Option<String>>("status").ok().flatten().unwrap_or_else(|| "definitief".to_string()),
        updated_at: row.get::<_, Option<String>>("updated_at").ok().flatten().unwrap_or_default(),
        include_electricity: row.get::<_, Option<i64>>("include_electricity").ok().flatten().unwrap_or(0) != 0,
        include_machine: row.get::<_, Option<i64>>("include_machine").ok().flatten().unwrap_or(0) != 0,
        include_extra: row.get::<_, Option<i64>>("include_extra").ok().flatten().unwrap_or(0) != 0,
        payment_status: row.get::<_, Option<String>>("payment_status").ok().flatten().unwrap_or_else(|| "open".to_string()),
        amount_paid_cents: row.get::<_, Option<i64>>("amount_paid_cents").ok().flatten().unwrap_or(0),
        due_date: row.get::<_, Option<String>>("due_date").ok().flatten().unwrap_or_default(),
        paid_date: row.get::<_, Option<String>>("paid_date").ok().flatten().unwrap_or_default(),
        vat_rate_bp: row.get::<_, Option<i64>>("vat_rate_bp").ok().flatten().unwrap_or(0),
        vat_inclusive: row.get::<_, Option<i64>>("vat_inclusive").ok().flatten().unwrap_or(0) != 0,
        language: row.get::<_, Option<String>>("language").ok().flatten().unwrap_or_default(),
        currency_code: row.get::<_, Option<String>>("currency_code").ok().flatten().unwrap_or_default(),
        client_id: row.get("client_id").ok(),
        order_id: row.get("order_id").ok(),
        quote_id: row.get("quote_id").ok(),
        items: Vec::new(),
    })
}

fn row_to_print_public(row: &Row<'_>) -> rusqlite::Result<PrintJob> {
    Ok(PrintJob {
        colors: Vec::new(),
        id: row.get("id").ok(),
        name: row.get("name")?,
        imported_at: row.get("imported_at")?,
        printer_model: row.get("printer_model").unwrap_or_default(),
        file_path: row.get("file_path").unwrap_or_default(),
        file_hash: row.get("file_hash").unwrap_or_default(),
        plate_count: row.get("plate_count").unwrap_or(1),
        quantity: row.get::<_, i64>("quantity").unwrap_or(1).max(1),
        print_time_seconds: row.get("print_time_seconds").unwrap_or(0),
        thumbnail_path: row.get("thumbnail_path").unwrap_or_default(),
        status: row.get("status").unwrap_or_else(|_| "new".to_string()),
        project_id: row.get("project_id").ok(),
        notes: row.get("notes").unwrap_or_default(),
        source_type: row.get("source_type").unwrap_or_default(),
        slicer_version: row.get("slicer_version").unwrap_or_default(),
        material_cost_cents: row.get("material_cost_cents").unwrap_or(0),
        energy_cost_cents: row.get("energy_cost_cents").unwrap_or(0),
        machine_cost_cents: row.get("machine_cost_cents").unwrap_or(0),
        extra_cost_cents: row.get("extra_cost_cents").unwrap_or(0),
        extra_cost_description: row.get("extra_cost_description").unwrap_or_default(),
        total_cost_cents: row.get("total_cost_cents").unwrap_or(0),
        energy_kwh: row.get("energy_kwh").unwrap_or(0.0),
        electricity_price_cents_per_kwh: row.get("electricity_price_cents_per_kwh").unwrap_or(0),
        printer_power_watts: row.get("printer_power_watts").unwrap_or(0),
        machine_rate_cents_per_hour: row.get("machine_rate_cents_per_hour").unwrap_or(0),
        invoice_id: row.get("invoice_id").ok(),
        paid_at: row.get::<_, Option<String>>("paid_at").ok().flatten().unwrap_or_default(),
        selected_from_status: row.get("selected_from_status").unwrap_or_default(),
        warnings: row
            .get::<_, String>("warnings_json")
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default(),
        metadata: row
            .get::<_, String>("metadata_json")
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(serde_json::Value::Null),
        created_at: row.get("created_at").unwrap_or_default(),
        updated_at: row.get("updated_at").unwrap_or_default(),
        printer_id: row.get("printer_id").ok(),
        electricity_profile_id: row.get("electricity_profile_id").ok(),
        custom_cost_cents: row.get::<_, Option<i64>>("custom_cost_cents").ok().flatten().unwrap_or(0),
        filaments: Vec::new(),
        project_name: row.get::<_, Option<String>>("project_name").ok().flatten().unwrap_or_default(),
        materials_summary: row.get::<_, Option<String>>("materials").ok().flatten().unwrap_or_default(),
        total_grams: row.get::<_, Option<f64>>("total_grams").ok().flatten().unwrap_or(0.0),
        invoice_number: row.get::<_, Option<String>>("invoice_number").ok().flatten().unwrap_or_default(),
    })
}
