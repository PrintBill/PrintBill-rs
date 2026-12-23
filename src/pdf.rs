//! Invoice PDF. A clean A4 document with the PrintBill header, one card per
//! print with its preview and filaments, and a total overview at the end. In
//! professional mode the company details and the billed-to block are added;
//! personal mode keeps the same layout without those business elements.

use std::fs::File;
use std::io::{BufWriter, Cursor};
use std::path::{Path, PathBuf};

use printpdf::path::{PaintMode, WindingOrder};
use printpdf::*;

use crate::format;
use crate::i18n::Lang;
use crate::models::{Invoice, InvoiceItem};

const PAGE_W: f32 = 210.0;
const PAGE_H: f32 = 297.0;
const MARGIN: f32 = 18.0;
const RIGHT: f32 = PAGE_W - MARGIN;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN;

/// Business details for the PDF. Personal mode ignores all company fields.
#[derive(Clone, Debug, Default)]
pub struct PdfProfile {
    pub professional: bool,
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
}

impl PdfProfile {
    fn company_title(&self, fallback: &str) -> String {
        if self.professional && !self.company_name.trim().is_empty() {
            self.company_name.trim().to_string()
        } else {
            fallback.to_string()
        }
    }

    fn address_lines(&self) -> Vec<String> {
        if !self.professional {
            return Vec::new();
        }
        let mut lines = Vec::new();
        if !self.company_address.trim().is_empty() {
            lines.push(self.company_address.trim().to_string());
        }
        let city = format!(
            "{} {}",
            self.company_postal_code.trim(),
            self.company_city.trim()
        );
        if !city.trim().is_empty() {
            lines.push(city.trim().to_string());
        }
        if !self.company_country.trim().is_empty() {
            lines.push(self.company_country.trim().to_string());
        }
        lines
    }

}

struct Ink;

impl Ink {
    // Brand colours from the PrintBill logo: deep navy, bright blue, cyan.
    const NAVY: (f32, f32, f32) = (0.031, 0.071, 0.157);
    const ACCENT: (f32, f32, f32) = (0.188, 0.565, 0.973);
    const CYAN: (f32, f32, f32) = (0.220, 0.816, 0.847);
    const TEXT: (f32, f32, f32) = (0.122, 0.161, 0.200);
    const MUTED: (f32, f32, f32) = (0.400, 0.439, 0.522);
    const BORDER: (f32, f32, f32) = (0.855, 0.890, 0.910);
    const LIGHT: (f32, f32, f32) = (0.961, 0.973, 0.980);
    const WHITE: (f32, f32, f32) = (1.0, 1.0, 1.0);
}

#[derive(Clone, Debug)]
struct FilamentLine {
    name: String,
    color: String,
    grams: f64,
    price_per_kg_cents: i64,
    cost_cents: i64,
}

struct Doc<'a> {
    pdf: PdfDocumentReference,
    regular: &'a IndirectFontRef,
    bold: &'a IndirectFontRef,
    lang: Lang,
    profile: &'a PdfProfile,
    logo: Option<::image::DynamicImage>,
    page: PdfPageIndex,
    layer: PdfLayerReference,
    page_number: usize,
    total_pages: usize,
}

impl<'a> Doc<'a> {
    fn color(rgb: (f32, f32, f32)) -> Color {
        Color::Rgb(Rgb::new(rgb.0, rgb.1, rgb.2, None))
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, fill: (f32, f32, f32)) {
        self.layer.set_fill_color(Self::color(fill));
        let points = vec![
            (Point::new(Mm(x), Mm(y)), false),
            (Point::new(Mm(x + w), Mm(y)), false),
            (Point::new(Mm(x + w), Mm(y + h)), false),
            (Point::new(Mm(x), Mm(y + h)), false),
        ];
        self.layer.add_polygon(Polygon {
            rings: vec![points],
            mode: PaintMode::Fill,
            winding_order: WindingOrder::NonZero,
        });
    }

    fn hline(&self, x1: f32, x2: f32, y: f32, thickness: f32, color: (f32, f32, f32)) {
        self.layer.set_outline_color(Self::color(color));
        self.layer.set_outline_thickness(thickness);
        self.layer.add_line(Line {
            points: vec![(Point::new(Mm(x1), Mm(y)), false), (Point::new(Mm(x2), Mm(y)), false)],
            is_closed: false,
        });
    }

    fn text(&self, text: &str, size: f32, x: f32, y: f32, color: (f32, f32, f32), bold: bool) {
        self.layer.set_fill_color(Self::color(color));
        let font = if bold { self.bold } else { self.regular };
        self.layer.use_text(text, size, Mm(x), Mm(y), font);
    }

    fn width(text: &str, size: f32, bold: bool) -> f32 {
        // Font size is in points, page positions are in millimetres.
        let mut em = 0.0;
        for c in text.chars() {
            em += match c {
                'A'..='Z' => 0.76,
                'a'..='z' => 0.53,
                '0'..='9' => 0.62,
                ' ' => 0.29,
                '\u{20ac}' => 0.60,
                ',' | '.' => 0.30,
                _ => 0.40,
            };
        }
        em * size * if bold { 1.06 } else { 1.0 } * 0.352_778
    }

    fn right(&self, text: &str, size: f32, x_right: f32, y: f32, color: (f32, f32, f32), bold: bool) {
        let width = Self::width(text, size, bold);
        self.text(text, size, x_right - width, y, color, bold);
    }

    fn t(&self, nl: &'static str, en: &'static str) -> &'static str {
        self.lang.pick(nl, en)
    }

    fn new_page(&mut self, invoice: &Invoice, continuation: bool) {
        let (page, layer) = self.pdf.add_page(Mm(PAGE_W), Mm(PAGE_H), self.t("Inhoud", "Content"));
        self.page = page;
        self.layer = self.pdf.get_page(page).get_layer(layer);
        self.page_number += 1;
        if continuation {
            self.header(invoice, true);
            self.footer(invoice);
        }
    }

    fn logo(&self, x: f32, y: f32, size: f32) -> bool {
        let Some(image) = &self.logo else {
            return false;
        };
        let width = image.width() as f32;
        let height = image.height() as f32;
        if width <= 0.0 || height <= 0.0 {
            return false;
        }
        let base_w = width / 300.0 * 25.4;
        let base_h = height / 300.0 * 25.4;
        let scale = (size / base_w).min(size / base_h);
        let draw_w = base_w * scale;
        let draw_h = base_h * scale;
        let offset_x = (size - draw_w) / 2.0;
        let offset_y = (size - draw_h) / 2.0;
        Image::from_dynamic_image(image).add_to_layer(
            self.layer.clone(),
            ImageTransform {
                translate_x: Some(Mm(x + offset_x)),
                translate_y: Some(Mm(y + offset_y)),
                scale_x: Some(scale),
                scale_y: Some(scale),
                dpi: Some(300.0),
                ..Default::default()
            },
        );
        true
    }

    fn header(&self, invoice: &Invoice, compact: bool) {
        if compact {
            self.logo(MARGIN, PAGE_H - 18.0, 11.0);
            self.text("PrintBill", 9.5, MARGIN + 14.5, PAGE_H - 14.5, Ink::NAVY, true);
            self.right(&invoice.document_number, 9.0, RIGHT, PAGE_H - 14.5, Ink::MUTED, true);
            self.hline(MARGIN, RIGHT, PAGE_H - 22.0, 0.5, Ink::BORDER);
            return;
        }

        // A white header with the real logo reads as an invoice, not a poster.
        self.rect(0.0, PAGE_H - 2.6, PAGE_W, 2.6, Ink::NAVY);
        let has_logo = self.logo(MARGIN, PAGE_H - 32.0, 24.0);
        let text_x = if has_logo { MARGIN + 28.0 } else { MARGIN };
        self.text("PrintBill", 13.0, text_x, PAGE_H - 16.0, Ink::NAVY, true);
        self.text(
            self.t("3D-printkosten", "3D print costs"),
            7.0,
            text_x,
            PAGE_H - 21.5,
            Ink::MUTED,
            false,
        );
        self.right(
            self.t("KOSTENAFREKENING", "COST STATEMENT"),
            17.0,
            RIGHT,
            PAGE_H - 16.0,
            Ink::NAVY,
            true,
        );
        self.right(&invoice.document_number, 9.5, RIGHT, PAGE_H - 23.0, Ink::ACCENT, true);
        self.right(
            &format::date(&invoice.created_at),
            8.0,
            RIGHT,
            PAGE_H - 28.5,
            Ink::MUTED,
            false,
        );
        self.hline(MARGIN, RIGHT, PAGE_H - 36.0, 0.5, Ink::BORDER);
        self.rect(MARGIN, PAGE_H - 37.2, 38.0, 1.2, Ink::ACCENT);
        self.rect(MARGIN + 38.0, PAGE_H - 37.2, 12.0, 1.2, Ink::CYAN);
    }

    fn footer(&self, invoice: &Invoice) {
        self.hline(MARGIN, RIGHT, 16.0, 0.4, Ink::BORDER);
        let name = self.profile.company_title("PrintBill");
        self.text(&name, 7.5, MARGIN, 10.5, Ink::MUTED, true);
        let name_width = Doc::width(&name, 7.5, true);
        self.text(
            &format!(
                "{}  |  {}",
                invoice.document_number,
                self.t("3D-printkosten", "3D print costs")
            ),
            7.5,
            MARGIN + name_width + 4.0,
            10.5,
            Ink::MUTED,
            false,
        );
        self.right(
            &format!(
                "{} {} {} {}",
                self.t("Pagina", "Page"),
                self.page_number,
                self.t("van", "of"),
                self.total_pages
            ),
            7.5,
            RIGHT,
            10.5,
            Ink::MUTED,
            false,
        );
    }

    fn fit(text: &str, size: f32, bold: bool, max_width: f32) -> String {
        if Self::width(text, size, bold) <= max_width {
            return text.to_string();
        }
        let mut out = text.to_string();
        while !out.is_empty() && Self::width(&format!("{out}..."), size, bold) > max_width {
            out.pop();
        }
        format!("{}...", out.trim_end())
    }

    fn wrap_lines(text: &str, size: f32, bold: bool, max_width: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for paragraph in text.lines() {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if !line.is_empty() && Self::width(&candidate, size, bold) > max_width {
                    lines.push(line);
                    line = word.to_string();
                } else {
                    line = candidate;
                }
            }
            if !line.is_empty() {
                lines.push(line);
            }
        }
        lines
    }

    fn draw_lines(
        &self,
        text: &str,
        size: f32,
        x: f32,
        y: f32,
        color: (f32, f32, f32),
        bold: bool,
        max_width: f32,
        line_height: f32,
    ) -> f32 {
        let mut baseline = y;
        let mut last = y;
        for raw in Self::wrap_lines(text, size, bold, max_width) {
            let line = Self::fit(&raw, size, bold, max_width);
            self.text(&line, size, x, baseline, color, bold);
            last = baseline;
            baseline -= line_height;
        }
        last
    }

    fn labeled_row(
        &self,
        label: &str,
        value: &str,
        x: f32,
        y: f32,
        label_w: f32,
        value_size: f32,
        value_bold: bool,
        value_color: (f32, f32, f32),
        max_width: f32,
        line_height: f32,
    ) -> f32 {
        self.text(
            &Self::fit(label, 6.2, true, label_w - 2.0),
            6.2,
            x,
            y,
            Ink::MUTED,
            true,
        );
        self.draw_lines(
            value,
            value_size,
            x + label_w,
            y,
            value_color,
            value_bold,
            max_width - label_w,
            line_height,
        )
    }

    fn sender_block(&self, top: f32, width: f32) -> f32 {
        self.text(self.t("VAN", "FROM"), 6.6, MARGIN, top, Ink::MUTED, true);
        let name_y = top - 5.4;
        let name = Self::fit(&self.profile.company_title("PrintBill"), 10.8, true, width);
        self.text(&name, 10.8, MARGIN, name_y, Ink::NAVY, true);
        let mut last = name_y;
        let address = self.profile.address_lines();
        if !address.is_empty() {
            let mut y = name_y - 5.0;
            for line in &address {
                last = self.draw_lines(line, 8.2, MARGIN, y, Ink::TEXT, false, width, 4.4);
                y = last - 4.4;
            }
        }
        let mut next_base = if address.is_empty() {
            name_y - 5.0
        } else {
            last - 4.4
        };
        let label_w = 27.0;
        let mut contact_rows: Vec<(&str, String)> = Vec::new();
        if !self.profile.company_phone.trim().is_empty() {
            contact_rows.push((
                self.t("Tel.", "Phone"),
                self.profile.company_phone.trim().to_string(),
            ));
        }
        if !self.profile.company_email.trim().is_empty() {
            contact_rows.push((
                self.t("E-mail", "Email"),
                self.profile.company_email.trim().to_string(),
            ));
        }
        if !self.profile.company_website.trim().is_empty() {
            contact_rows.push((
                self.t("Website", "Website"),
                self.profile.company_website.trim().to_string(),
            ));
        }
        if !contact_rows.is_empty() {
            next_base -= 1.4;
            for (index, (label, value)) in contact_rows.iter().enumerate() {
                if index > 0 {
                    next_base = last - 4.1;
                }
                last = self.labeled_row(
                    label,
                    value,
                    MARGIN,
                    next_base,
                    label_w,
                    7.2,
                    false,
                    Ink::TEXT,
                    width,
                    4.1,
                );
            }
            next_base = last - 4.1;
        }
        let vat = self.profile.company_vat.trim();
        if !vat.is_empty() {
            next_base -= 1.6;
            last = self.labeled_row(
                self.t("BTW/KvK", "VAT/Company no."),
                vat,
                MARGIN,
                next_base,
                label_w,
                7.4,
                true,
                Ink::NAVY,
                width,
                4.1,
            );
        }
        last
    }

    fn payment_details(&self, invoice: &Invoice, top: f32) -> f32 {
        let number = invoice.document_number.trim();
        let instruction = match self.lang {
            Lang::Nl => format!("Te betalen binnen 14 dagen, onder vermelding van factuurnummer {number}."),
            Lang::En => format!("Payable within 14 days, stating invoice number {number}."),
            Lang::Fr => format!("À payer dans les 14 jours, en mentionnant le numéro de facture {number}."),
            Lang::De => format!("Zahlbar innerhalb von 14 Tagen unter Angabe der Rechnungsnummer {number}."),
            Lang::Es => format!("Pagar en un plazo de 14 días, indicando el número de factura {number}."),
        };
        let due_date = if !invoice.due_date.trim().is_empty() {
            crate::format::parse_date(&invoice.due_date)
                .map(|d| crate::format::format_date(d, self.lang))
        } else {
            crate::format::parse_datetime(&invoice.created_at)
                .map(|value| crate::format::format_date((value + chrono::Duration::days(14)).date(), self.lang))
        };

        let panel_x = MARGIN;
        let panel_w = CONTENT_W;
        let pad_x = 7.0;
        let left_x = panel_x + pad_x;
        let right_col_w = 62.0;
        let divider_x = panel_x + panel_w - right_col_w;
        let has_bank = !self.profile.company_iban.trim().is_empty()
            || !self.profile.company_bic.trim().is_empty();
        let left_w = if has_bank {
            divider_x - left_x - 4.0
        } else {
            panel_w - 2.0 * pad_x
        };
        let bank_x = divider_x + 6.0;
        let bank_w = panel_x + panel_w - pad_x - bank_x;

        let heading_y = top - 5.0;
        let content_y = top - 9.8;
        let instruction_lines = Self::wrap_lines(&instruction, 7.0, false, left_w - 2.0);
        let instruction_count = instruction_lines.len().max(1) as f32;
        let instruction_last = content_y - (instruction_count - 1.0) * 4.0;
        let due_y = due_date
            .as_ref()
            .map(|_| instruction_last - 4.4);
        let left_last = due_y.unwrap_or(instruction_last);

        let mut bank_plan: Vec<(&str, Vec<String>)> = Vec::new();
        if !self.profile.company_iban.trim().is_empty() {
            bank_plan.push((
                "IBAN",
                Self::wrap_lines(
                    self.profile.company_iban.trim(),
                    7.4,
                    true,
                    bank_w - 14.0,
                ),
            ));
        }
        if !self.profile.company_bic.trim().is_empty() {
            bank_plan.push((
                "BIC",
                Self::wrap_lines(
                    self.profile.company_bic.trim(),
                    7.4,
                    true,
                    bank_w - 14.0,
                ),
            ));
        }
        let mut bank_draw: Vec<(&str, Vec<String>, f32)> = Vec::new();
        let mut bank_last = content_y;
        let mut bank_y = content_y;
        for (index, (label, lines)) in bank_plan.iter().enumerate() {
            if index > 0 {
                bank_y = bank_last - 4.5;
            }
            bank_draw.push((label, lines.clone(), bank_y));
            bank_last = bank_y - (lines.len().max(1) as f32 - 1.0) * 4.0;
        }
        let bottom_baseline = if has_bank && bank_last < left_last {
            bank_last
        } else {
            left_last
        };
        let height = top - bottom_baseline + 4.2;
        let bottom = top - height;
        self.rect(panel_x, bottom, panel_w, height, Ink::LIGHT);
        self.text(
            self.t("BETAALGEGEVENS", "PAYMENT DETAILS"),
            6.2,
            left_x,
            heading_y,
            Ink::MUTED,
            true,
        );
        let mut y = content_y;
        for line in &instruction_lines {
            self.text(
                &Self::fit(line, 7.0, false, left_w - 2.0),
                7.0,
                left_x,
                y,
                Ink::TEXT,
                false,
            );
            y -= 4.0;
        }
        if let Some(due) = due_date {
            let due_y = due_y.unwrap_or(content_y);
            self.text(
                self.t("Vervaldatum", "Due date"),
                6.2,
                left_x,
                due_y,
                Ink::MUTED,
                true,
            );
            self.text(&due, 7.3, left_x + 22.0, due_y, Ink::NAVY, true);
        }
        if has_bank {
            self.rect(
                divider_x - 0.125,
                bottom + 4.0,
                0.25,
                height - 8.0,
                Ink::BORDER,
            );
            self.text(
                self.t("BANKGEGEVENS", "BANK DETAILS"),
                6.2,
                bank_x,
                heading_y,
                Ink::MUTED,
                true,
            );
            for (label, lines, start_y) in bank_draw {
                self.text(label, 6.2, bank_x, start_y, Ink::MUTED, true);
                let mut line_y = start_y;
                for line in lines {
                    self.text(
                        &Self::fit(&line, 7.4, true, bank_w - 14.0),
                        7.4,
                        bank_x + 14.0,
                        line_y,
                        Ink::NAVY,
                        true,
                    );
                    line_y -= 4.0;
                }
            }
        }
        bottom
    }

    fn recipient_block(
        &self,
        invoice: &Invoice,
        top: f32,
        x: f32,
        width: f32,
        professional: bool,
    ) -> Option<f32> {
        if !invoice.has_customer() {
            return None;
        }
        let heading = if professional {
            self.t("FACTUUR AAN", "BILLED TO")
        } else {
            self.t("VOOR", "PREPARED FOR")
        };
        self.text(heading, 6.6, x, top, Ink::MUTED, true);
        let mut last = top;

        // Statements made before the structured customer fields keep the old
        // name / school / class layout.
        if invoice.uses_legacy_customer() {
            let mut y = top - 5.6;
            if !invoice.user_name.trim().is_empty() {
                let name = Self::fit(invoice.user_name.trim(), 10.8, true, width);
                self.text(&name, 10.8, x, y, Ink::NAVY, true);
                last = y;
                y -= 5.4;
            }
            for value in [invoice.school.trim(), invoice.class_name.trim()] {
                if !value.is_empty() {
                    last = self.draw_lines(value, 8.4, x, y, Ink::TEXT, false, width, 4.6);
                    y = last - 4.6;
                }
            }
            return Some(last);
        }

        // Same typography and rhythm as the sender block, mirrored on the right.
        let mut y = top - 5.4;
        let display = invoice.customer_display_name();
        if !display.is_empty() {
            let name = Self::fit(&display, 10.8, true, width);
            self.text(&name, 10.8, x, y, Ink::NAVY, true);
            last = y;
            y -= 5.0;
        }
        if let Some(person) = invoice.customer_contact_name() {
            let line = format!("{} {}", self.t("T.a.v.", "Attn."), person);
            last = self.draw_lines(&line, 8.2, x, y, Ink::TEXT, false, width, 4.4);
            y = last - 4.4;
        }
        for line in invoice.customer_address_lines() {
            last = self.draw_lines(&line, 8.2, x, y, Ink::TEXT, false, width, 4.4);
            y = last - 4.4;
        }
        Some(last)
    }

    fn thumbnail(&self, path: &str, x: f32, y: f32, size: f32) -> bool {
        let Some(image) = load_thumbnail(path) else {
            return false;
        };
        let width = image.width() as f32;
        let height = image.height() as f32;
        if width <= 0.0 || height <= 0.0 {
            return false;
        }
        let base_w = width / 300.0 * 25.4;
        let base_h = height / 300.0 * 25.4;
        let scale = (size / base_w).min(size / base_h);
        let draw_w = base_w * scale;
        let draw_h = base_h * scale;
        // Center the image in its square so landscape previews look right.
        let offset_x = (size - draw_w) / 2.0;
        let offset_y = (size - draw_h) / 2.0;
        Image::from_dynamic_image(&image).add_to_layer(
            self.layer.clone(),
            ImageTransform {
                translate_x: Some(Mm(x + offset_x)),
                translate_y: Some(Mm(y + offset_y)),
                scale_x: Some(scale),
                scale_y: Some(scale),
                dpi: Some(300.0),
                ..Default::default()
            },
        );
        true
    }

    fn filament_lines(item: &InvoiceItem) -> Vec<FilamentLine> {
        let mut out: Vec<FilamentLine> = Vec::new();
        if let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(&item.filaments_json) {
            for value in values {
                let text_of = |key: &str| {
                    value
                        .get(key)
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string()
                };
                let brand = text_of("brand");
                let kind = text_of("type");
                let name = text_of("name");
                let mut material = if !kind.is_empty() {
                    kind.clone()
                } else if !name.is_empty() {
                    name.clone()
                } else {
                    String::new()
                };
                if material.is_empty() {
                    material = item.filament_summary.trim().to_string();
                }
                let label = if !brand.is_empty() && !material.is_empty() {
                    format!("{brand} · {material}")
                } else if !material.is_empty() {
                    material
                } else {
                    brand
                };
                let grams = value.get("grams").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let price = value
                    .get("price_per_kg_cents")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let cost = value
                    .get("material_cost_cents")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let color = text_of("color");
                if label.is_empty() && grams <= 0.0 && cost == 0 && color.is_empty() {
                    continue;
                }
                out.push(FilamentLine {
                    name: if label.is_empty() {
                        "Filament".to_string()
                    } else {
                        label
                    },
                    color,
                    grams,
                    price_per_kg_cents: price,
                    cost_cents: cost,
                });
            }
        }
        if out.is_empty() {
            // Old statements without a filament payload keep one summary row.
            out.push(FilamentLine {
                name: if item.filament_summary.trim().is_empty() {
                    "Filament".to_string()
                } else {
                    item.filament_summary.trim().to_string()
                },
                color: String::new(),
                grams: item.total_grams,
                price_per_kg_cents: 0,
                cost_cents: item.material_cost_cents,
            });
        }
        out
    }

    const CARD_H: f32 = 44.0;
    const THUMB: f32 = 38.0;
    const TABLE_HEAD_H: f32 = 6.0;
    const TABLE_ROW_H: f32 = 6.6;
    const TE_VERGOEDEN_H: f32 = 26.0;

    /// Draw the colour swatch. A missing or invalid colour gets a neutral grey
    /// swatch, so every filament row always has a visible square.
    fn swatch(&self, hex: &str, x: f32, y: f32) -> bool {
        let raw = hex.trim().trim_start_matches('#');
        let mut fill = (0.82, 0.85, 0.88);
        let mut valid = false;
        if raw.len() == 6 {
            let parse = |part: &str| u8::from_str_radix(part, 16).ok();
            if let (Some(r), Some(g), Some(b)) = (
                parse(&raw[0..2]),
                parse(&raw[2..4]),
                parse(&raw[4..6]),
            ) {
                fill = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
                valid = true;
            }
        }
        let size = 4.4;
        self.rect(x, y, size, size, fill);
        self.rect(x - 0.2, y + size, size + 0.4, 0.2, Ink::BORDER);
        self.rect(x - 0.2, y - 0.2, size + 0.4, 0.2, Ink::BORDER);
        self.rect(x - 0.2, y, 0.2, size, Ink::BORDER);
        self.rect(x + size, y, 0.2, size, Ink::BORDER);
        valid
    }

    fn item_card(&self, number: usize, item: &InvoiceItem, top: f32) -> f32 {
        let card_h = Self::CARD_H;
        let bottom = top - card_h;
        self.rect(MARGIN, bottom, CONTENT_W, card_h, Ink::LIGHT);

        // A large preview is the main visual part of every print card.
        let thumb = Self::THUMB;
        let tx = MARGIN + 5.0;
        let ty = bottom + (card_h - thumb) / 2.0;
        self.rect(tx - 0.4, ty - 0.4, thumb + 0.8, thumb + 0.8, Ink::BORDER);
        self.rect(tx, ty, thumb, thumb, Ink::WHITE);
        if !self.thumbnail(&item.thumbnail_path, tx, ty, thumb) {
            self.text("3D", 10.5, tx + 12.0, ty + thumb / 2.0 - 2.0, Ink::MUTED, true);
        }

        let text_x = tx + thumb + 6.0;
        let max_w = RIGHT - text_x - 5.0;
        let num = format!("{number:02}");
        let name_size = 13.5;
        self.text(&num, 11.5, text_x, top - 11.8, Ink::MUTED, true);
        let num_w = Doc::width(&num, 11.5, true);
        let name_x = text_x + num_w + 3.0;
        let name_max = (RIGHT - 5.0 - name_x).max(40.0);
        let wrapped = Self::wrap_lines(item.print_name.trim(), name_size, true, name_max);
        let too_many = wrapped.len() > 2;
        let mut name_lines: Vec<String> = wrapped.into_iter().take(2).collect();
        if too_many {
            if let Some(last) = name_lines.last_mut() {
                *last = Self::fit(&format!("{last}..."), name_size, true, name_max);
            }
        }
        if name_lines.is_empty() {
            name_lines.push(String::new());
        }
        for (index, line) in name_lines.iter().enumerate() {
            self.text(
                line,
                name_size,
                name_x,
                top - 11.8 - index as f32 * 7.2,
                Ink::NAVY,
                true,
            );
        }
        let two_lines = name_lines.len() > 1;

        let qty = item.quantity.max(1);
        let unit = if qty == 1 {
            self.t("exemplaar", "copy")
        } else {
            self.t("exemplaren", "copies")
        };
        let time = format::duration_for(item.print_time_seconds, self.lang);
        let mut parts: Vec<String> = vec![format!("{qty} {unit}")];
        if !item.printer_model.trim().is_empty() {
            parts.push(item.printer_model.trim().to_string());
        }
        if item.print_time_seconds > 0 {
            parts.push(time);
        }
        if item.total_grams > 0.0 {
            parts.push(format::grams(item.total_grams));
        }
        let subtitle_y = if two_lines { top - 26.0 } else { top - 20.6 };
        let subtitle = Doc::fit(&parts.join(" · "), 9.0, false, max_w);
        self.text(&subtitle, 9.0, text_x, subtitle_y, Ink::MUTED, false);

        let line_y = if two_lines { top - 36.4 } else { top - 31.0 };
        let label1 = self.t("Filamentkosten", "Filament cost");
        let value1 = format::money(item.material_cost_cents);
        self.text(label1, 9.5, text_x, line_y, Ink::MUTED, false);
        let x1 = text_x + Doc::width(label1, 9.5, false) + 1.8;
        self.text(&value1, 10.2, x1, line_y, Ink::TEXT, true);
        let x2 = x1 + Doc::width(&value1, 10.2, true) + 7.0;
        let label2 = self.t("Printtotaal", "Print total");
        self.text(label2, 9.5, x2, line_y, Ink::MUTED, false);
        let x3 = x2 + Doc::width(label2, 9.5, false) + 1.8;
        self.text(&format::money(item.total_cents), 10.2, x3, line_y, Ink::NAVY, true);
        bottom
    }

    fn item_table(&self, item: &InvoiceItem, top: f32) -> f32 {
        let lines = Self::filament_lines(item);
        let col_color = MARGIN + 65.0;
        let col_weight_r = MARGIN + 118.0;
        let col_price_r = MARGIN + 153.0;
        let head_baseline = top - 4.0;
        self.text("FILAMENT", 6.4, MARGIN, head_baseline, Ink::MUTED, true);
        self.text(self.t("KLEUR", "COLOUR"), 6.4, col_color, head_baseline, Ink::MUTED, true);
        self.right(self.t("GEWICHT", "WEIGHT"), 6.4, col_weight_r, head_baseline, Ink::MUTED, true);
        self.right(self.t("PRIJS / KG", "PRICE / KG"), 6.4, col_price_r, head_baseline, Ink::MUTED, true);
        self.right(self.t("KOSTEN", "COST"), 6.4, RIGHT, head_baseline, Ink::MUTED, true);
        self.hline(MARGIN, RIGHT, top - Self::TABLE_HEAD_H, 0.45, Ink::NAVY);

        let row_h = Self::TABLE_ROW_H;
        let mut y = top - Self::TABLE_HEAD_H;
        for (index, line) in lines.iter().enumerate() {
            let baseline = y - 4.4;
            let name = Doc::fit(&line.name, 8.0, false, col_color - MARGIN - 3.0);
            self.text(&name, 8.0, MARGIN, baseline, Ink::TEXT, false);
            let valid = self.swatch(&line.color, col_color, baseline - 1.1);
            let cx = col_color + 6.2;
            if valid {
                let color_w = (col_weight_r - 22.0) - cx;
                let label = format::color_label(&line.color, self.lang);
                let color_text = Doc::fit(&label, 7.8, false, color_w.max(10.0));
                self.text(&color_text, 7.8, cx, baseline, Ink::TEXT, false);
            } else {
                self.text("—", 7.8, cx, baseline, Ink::MUTED, false);
            }
            self.right(&format::grams(line.grams), 8.0, col_weight_r, baseline, Ink::TEXT, false);
            let price = if line.price_per_kg_cents > 0 {
                format::money(line.price_per_kg_cents)
            } else {
                "—".to_string()
            };
            self.right(&price, 8.0, col_price_r, baseline, Ink::TEXT, false);
            self.right(&format::money(line.cost_cents), 8.0, RIGHT, baseline, Ink::TEXT, false);
            y -= row_h;
            if index + 1 < lines.len() {
                self.hline(MARGIN, RIGHT, y, 0.25, Ink::BORDER);
            }
        }
        self.hline(MARGIN, RIGHT, y, 0.45, Ink::BORDER);
        y
    }

    fn total_rows(invoice: &Invoice) -> usize {
        1 + if invoice.include_electricity { 1 } else { 0 }
            + if invoice.include_machine { 1 } else { 0 }
            + if invoice.include_extra || invoice.extra_cost_cents > 0 { 1 } else { 0 }
            + if invoice.vat_rate_bp > 0 { 2 } else { 0 }
    }

    fn totals_height(invoice: &Invoice, compact: bool) -> f32 {
        if compact {
            36.8 + Self::total_rows(invoice) as f32 * 5.2
        } else {
            42.4 + Self::total_rows(invoice) as f32 * 6.2
        }
    }

    /// Height from the "Totaaloverzicht" heading down to the bottom of the
    /// payment panel (personal) or the last note/footer line (professional).
    fn total_block_height(&self, invoice: &Invoice, compact: bool) -> f32 {
        let base = Self::totals_height(invoice, compact);
        if self.profile.professional {
            base + 4.0 + self.tail_reserve(invoice)
        } else {
            base + if compact { 2.5 } else { 5.0 } + Self::TE_VERGOEDEN_H
        }
    }

    fn tail_reserve(&self, invoice: &Invoice) -> f32 {
        if !self.profile.professional {
            return 5.0 + Self::TE_VERGOEDEN_H;
        }
        let mut height = 40.0;
        let note = invoice.notes.trim();
        if !note.is_empty() {
            height += 8.0 + Self::wrap_lines(note, 7.5, false, CONTENT_W).len() as f32 * 4.6;
        }
        let footer_note = self.profile.company_footer.trim();
        if !footer_note.is_empty() {
            height += Self::wrap_lines(footer_note, 7.2, false, CONTENT_W).len() as f32 * 4.4 + 2.0;
        }
        height
    }

    fn total_overview(
        &self,
        invoice: &Invoice,
        items: &[InvoiceItem],
        top: f32,
        compact: bool,
    ) -> f32 {
        self.text(
            self.t("Totaaloverzicht", "Total summary"),
            11.5,
            MARGIN,
            top,
            Ink::NAVY,
            true,
        );

        let strip_top = top - if compact { 3.5 } else { 6.5 };
        let strip_h = 17.0;
        let strip_bottom = strip_top - strip_h;
        self.rect(MARGIN, strip_bottom, CONTENT_W, strip_h, Ink::LIGHT);
        self.rect(MARGIN, strip_bottom, 2.4, strip_h, Ink::ACCENT);

        let mut printers: Vec<String> = Vec::new();
        for item in items {
            let model = item.printer_model.trim();
            if !model.is_empty() && !printers.iter().any(|p| p.eq_ignore_ascii_case(model)) {
                printers.push(model.to_string());
            }
        }
        let printer_text = if printers.is_empty() {
            "—".to_string()
        } else {
            printers.join(", ")
        };
        let time = format::duration_for(invoice.total_time_seconds, self.lang);
        let cells: Vec<(&str, String)> = vec![
            (self.t("AANTAL PRINTS", "PRINTS"), invoice.print_count.to_string()),
            (self.t("TOTAAL GEWICHT", "TOTAL WEIGHT"), format::grams(invoice.total_grams)),
            (self.t("TOTALE PRINTTIJD", "TOTAL PRINT TIME"), time),
            (self.t("PRINTERMODEL", "PRINTER MODEL"), printer_text),
        ];
        let inner_x = MARGIN + 2.4 + 5.0;
        let inner_w = CONTENT_W - 2.4 - 10.0;
        let cell_w = inner_w / cells.len() as f32;
        let label_y = strip_top - 5.8;
        let value_y = strip_top - 12.6;
        for (index, (label, value)) in cells.iter().enumerate() {
            let x = inner_x + index as f32 * cell_w + 2.0;
            let max_w = cell_w - 4.0;
            self.text(&Self::fit(label, 5.7, true, max_w), 5.7, x, label_y, Ink::MUTED, true);
            self.text(&Self::fit(value, 9.2, true, max_w), 9.2, x, value_y, Ink::NAVY, true);
        }

        let mut rows: Vec<(String, i64)> = Vec::new();
        rows.push((self.t("Materiaalkosten", "Material costs").to_string(), invoice.material_cost_cents));
        if invoice.include_electricity {
            rows.push((self.t("Elektriciteit", "Electricity").to_string(), invoice.energy_cost_cents));
        }
        if invoice.include_machine {
            rows.push((self.t("Machine", "Machine").to_string(), invoice.machine_cost_cents));
        }
        if invoice.include_extra || invoice.extra_cost_cents > 0 {
            rows.push((self.t("Overige kosten", "Other costs").to_string(), invoice.extra_cost_cents));
        }
        let (vat_excl, vat_amount, vat_incl) = invoice.vat_breakdown();
        if invoice.vat_rate_bp > 0 {
            rows.push((format!("{} ({:.2}%)", self.t("Exclusief btw", "Excluding VAT"), invoice.vat_rate_bp as f64 / 100.0), vat_excl));
            rows.push((format!("{} ({:.2}%)", self.t("Btw", "VAT"), invoice.vat_rate_bp as f64 / 100.0), vat_amount));
        }
        let label_x = MARGIN + CONTENT_W * 0.52;
        let row_start = strip_bottom - if compact { 4.4 } else { 6.4 };
        let row_step = if compact { 5.2 } else { 6.2 };
        let mut y = row_start;
        for (label, amount) in &rows {
            self.text(label, 8.4, label_x, y, Ink::TEXT, false);
            self.right(&format::money(*amount), 8.8, RIGHT - 5.0, y, Ink::NAVY, true);
            y -= row_step;
        }

        let bar_top = y - if compact { 0.4 } else { 1.0 };
        let bar_h = 11.5;
        let bar_bottom = bar_top - bar_h;
        self.rect(MARGIN, bar_bottom, CONTENT_W, bar_h, Ink::NAVY);
        self.text(
            self.t("EINDTOTAAL", "GRAND TOTAL"),
            8.8,
            MARGIN + 7.0,
            bar_bottom + 4.1,
            Ink::WHITE,
            true,
        );
        self.right(
            &format::money(vat_incl),
            12.5,
            RIGHT - 7.0,
            bar_bottom + 3.8,
            Ink::WHITE,
            true,
        );
        bar_bottom
    }

    /// Closing "TE VERGOEDEN / AMOUNT DUE" panel for personal statements.
    fn te_vergoeden(&self, invoice: &Invoice, top: f32) -> f32 {
        let height = Self::TE_VERGOEDEN_H;
        let bottom = top - height;
        self.rect(MARGIN, bottom, CONTENT_W, height, Ink::LIGHT);
        self.rect(MARGIN, bottom, 2.4, height, Ink::NAVY);
        self.text(
            self.t("TE VERGOEDEN", "AMOUNT DUE"),
            7.0,
            MARGIN + 7.0,
            top - 7.2,
            Ink::MUTED,
            true,
        );
        let amount = format::money(invoice.grand_total_cents());
        let amount_size = 17.0;
        let amount_w = Doc::width(&amount, amount_size, true);
        let area_center = MARGIN + 88.0;
        let amount_x = (area_center - amount_w / 2.0).max(MARGIN + 42.0);
        self.text(&amount, amount_size, amount_x, bottom + 8.8, Ink::NAVY, true);

        let right_x = MARGIN + 122.0;
        let max_w = RIGHT - right_x - 4.0;
        self.text("Document", 6.6, right_x, top - 7.2, Ink::MUTED, true);
        let number = Self::fit(invoice.document_number.trim(), 9.4, true, max_w);
        self.text(&number, 9.4, right_x, top - 12.4, Ink::NAVY, true);
        let description = self.t(
            "Kostenafrekening voor de hierboven gespecificeerde 3D-printopdrachten.",
            "Cost statement for the 3D prints specified above.",
        );
        self.draw_lines(description, 6.8, right_x, top - 17.6, Ink::MUTED, false, max_w, 3.8);
        bottom
    }

}

fn load_logo() -> Option<::image::DynamicImage> {
    let image = ::image::load_from_memory(include_bytes!("../assets/logo.png")).ok()?;
    let rgba = image.thumbnail(600, 600).to_rgba8();
    let (width, height) = rgba.dimensions();
    // printpdf writes an invalid soft mask for RGBA images in some viewers.
    // Composite the logo on white and embed a plain RGB image instead.
    let mut rgb = ::image::RgbImage::new(width, height);
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let alpha = pixel[3] as u32;
        let blend = |channel: u8| {
            ((channel as u32 * alpha + 255 * (255 - alpha)) / 255) as u8
        };
        rgb.put_pixel(
            x,
            y,
            ::image::Rgb([blend(pixel[0]), blend(pixel[1]), blend(pixel[2])]),
        );
    }
    Some(::image::DynamicImage::ImageRgb8(rgb))
}

fn load_thumbnail(path: &str) -> Option<::image::DynamicImage> {
    if path.trim().is_empty() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let image = ::image::load_from_memory(&bytes).ok()?;
    let max = 450;
    let image = if image.width() > max || image.height() > max {
        image.thumbnail(max, max)
    } else {
        image
    };
    // printpdf writes an invalid soft mask for RGBA images. Composite the
    // thumbnail on white and embed a plain RGB image instead, so previews show
    // in every PDF viewer.
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut rgb = ::image::RgbImage::new(width, height);
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let alpha = pixel[3] as u32;
        let blend = |channel: u8| {
            ((channel as u32 * alpha + 255 * (255 - alpha)) / 255) as u8
        };
        rgb.put_pixel(
            x,
            y,
            ::image::Rgb([blend(pixel[0]), blend(pixel[1]), blend(pixel[2])]),
        );
    }
    Some(::image::DynamicImage::ImageRgb8(rgb))
}

pub fn generate(
    invoice: &Invoice,
    items: &[InvoiceItem],
    export_dir: &Path,
    lang: Lang,
    profile: &PdfProfile,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(export_dir).map_err(|e| format!("De exportmap kon niet worden gemaakt: {e}"))?;
    if invoice.document_number.trim().is_empty() {
        return Err("Het documentnummer ontbreekt.".to_string());
    }
    let customer_name = invoice.customer_display_name();
    let slug = if customer_name.trim().is_empty() {
        String::new()
    } else {
        format!("_{}", format::slugify(&customer_name))
    };
    let word = match lang {
        Lang::Nl => "kostenafrekening",
        Lang::En => "cost-statement",
        Lang::Fr => "releve-de-couts",
        Lang::De => "kostenabrechnung",
        Lang::Es => "estado-de-costes",
    };
    let mut target = export_dir.join(format!("{}_{}{}.pdf", invoice.document_number, word, slug));
    let mut counter = 1;
    while target.exists() {
        target = export_dir.join(format!(
            "{}_{}{}_{}.pdf",
            invoice.document_number, word, slug, counter
        ));
        counter += 1;
    }

    let title = match lang {
        Lang::Nl => "PrintBill kostenafrekening",
        Lang::En => "PrintBill cost statement",
        Lang::Fr => "PrintBill relevé de coûts",
        Lang::De => "PrintBill Kostenabrechnung",
        Lang::Es => "PrintBill estado de costes",
    };
    let previous_format = format::context();
    let pdf_currency = if invoice.currency_code.trim().is_empty() {
        previous_format.currency
    } else {
        format::Currency::from_code(&invoice.currency_code)
    };
    format::set_context(lang, pdf_currency);
    let (pdf, page, layer) = PdfDocument::new(title, Mm(PAGE_W), Mm(PAGE_H), "Inhoud");
    let regular = pdf
        .add_external_font(Cursor::new(&include_bytes!("../assets/fonts/DejaVuSans.ttf")[..]))
        .map_err(|e| format!("Lettertype laden mislukt: {e}"))?;
    let bold = pdf
        .add_external_font(Cursor::new(&include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf")[..]))
        .map_err(|e| format!("Lettertype laden mislukt: {e}"))?;
    let layer_ref = pdf.get_page(page).get_layer(layer);

    let mut doc = Doc {
        pdf,
        regular: &regular,
        bold: &bold,
        lang,
        profile,
        logo: load_logo(),
        page,
        layer: layer_ref,
        page_number: 1,
        total_pages: 1,
    };

    let bottom_limit = 20.5;
    let first_items_top;

    // Statements with one or two prints must fit on a single page together
    // with the total overview. Tighten only the outer spacing around the header
    // and between blocks; cards, images and font sizes stay unchanged.
    let compact_first = items.len() <= 2;

    // Draw the first page header and the party blocks before pagination, so the
    // print cards use exactly the space that is left on the page.
    doc.header(invoice, false);
    let party_top = PAGE_H - if compact_first { 41.0 } else { 45.0 };
    let party_gap = 8.0;
    let party_width = (CONTENT_W - party_gap) / 2.0;
    let right_col = MARGIN + CONTENT_W - party_width;
    let mut last_party: Option<f32> = None;
    if profile.professional {
        last_party = Some(doc.sender_block(party_top, party_width));
        if let Some(recipient_last) =
            doc.recipient_block(invoice, party_top, right_col, party_width, true)
        {
            last_party = Some(last_party.map_or(recipient_last, |value| value.min(recipient_last)));
        }
    } else if let Some(recipient_last) =
        doc.recipient_block(invoice, party_top, MARGIN, party_width, false)
    {
        last_party = Some(recipient_last);
    }
    let first_heading_y = match last_party {
        Some(last) => last - if compact_first { 6.0 } else { 9.5 },
        None => PAGE_H - 54.0,
    };
    first_items_top = first_heading_y - if compact_first { 5.0 } else { 6.5 };

    // Fixed pagination by print count: at most two cards per page. The total
    // overview shares the page with one or two prints, and with the last print
    // when the count is odd. With an even count of four or more it gets its own
    // page so full pairs stay together.
    const MAX_PRINTS_PER_PAGE: usize = 2;
    let mut pages: Vec<Vec<usize>> = Vec::new();
    for chunk in (0..items.len()).collect::<Vec<usize>>().chunks(MAX_PRINTS_PER_PAGE) {
        pages.push(chunk.to_vec());
    }
    if pages.is_empty() {
        pages.push(Vec::new());
    }
    let count = items.len();
    let separate_total = count >= 3
        && pages
            .last()
            .map(|page| page.len() >= MAX_PRINTS_PER_PAGE)
            .unwrap_or(false);
    if separate_total {
        pages.push(Vec::new());
    }
    let compact_total = count <= 2;
    let cont_items_top = PAGE_H - 33.0 - 6.5;
    let item_gap = if compact_first { 3.5 } else { 6.5 };
    let block_height = |page: &Vec<usize>| -> f32 {
        page.iter()
            .map(|&index| {
                let rows = Doc::filament_lines(&items[index]).len().max(1) as f32;
                Doc::CARD_H + Doc::TABLE_HEAD_H + rows * Doc::TABLE_ROW_H + item_gap
            })
            .sum()
    };
    if !items.is_empty() {
        let last_page = pages.len() - 1;
        let last_has_prints = !pages[last_page].is_empty();
        if last_has_prints {
            let start = if last_page == 0 {
                first_items_top
            } else {
                cont_items_top
            };
            let natural_top = start - block_height(&pages[last_page]) - 1.0;
            let needed = 1.0 + doc.total_block_height(invoice, compact_total);
            let fits = natural_top - needed >= bottom_limit;
            if !fits {
                // Never push one print to the next page for a pair, and never
                // let the totals overlap the cards or footer. Only the total
                // overview moves to its own page when there is truly no room.
                pages.push(Vec::new());
            }
        }
    }
    let total_pages = pages.len().max(1);
    doc.total_pages = total_pages;

    let mut running_number = 0usize;
    for (page_index, page_items) in pages.iter().enumerate() {
        let mut y;
        if page_index == 0 {
            doc.text(doc.t("Specificatie", "Details"), 12.0, MARGIN, first_heading_y, Ink::NAVY, true);
            let count = invoice.print_count;
            let unit = if count == 1 {
                doc.t("print", "print")
            } else {
                doc.t("prints", "prints")
            };
            doc.right(&format!("{count} {unit}"), 7.4, RIGHT, first_heading_y, Ink::MUTED, false);
            y = first_items_top;
        } else {
            doc.new_page(invoice, true);
            if !page_items.is_empty() || items.is_empty() {
                y = PAGE_H - 33.0;
                doc.text(
                    doc.t("Specificatie · vervolg", "Details · continued"),
                    11.0,
                    MARGIN,
                    y,
                    Ink::NAVY,
                    true,
                );
                y -= 6.5;
            } else {
                y = PAGE_H - 35.0;
            }
        }

        if page_items.is_empty() && items.is_empty() {
            doc.text(
                doc.t("Geen prints in deze afrekening.", "No prints in this statement."),
                9.0,
                MARGIN,
                y - 6.0,
                Ink::MUTED,
                false,
            );
            y -= 14.0;
        }

        for &item_index in page_items {
            running_number += 1;
            let item = &items[item_index];
            y = doc.item_card(running_number, item, y);
            y = doc.item_table(item, y);
            y -= item_gap;
        }

        if page_index + 1 == total_pages {
            let totals_only_page = page_items.is_empty() && !items.is_empty();
            let natural_top = if totals_only_page {
                // A page with only the total overview starts at the top so
                // the whole page is used for it.
                PAGE_H - 45.0
            } else {
                y - 1.0
            };
            // Keep the total overview at the foot of the last page. When the
            // prints reach that point, the overview simply follows them.
            let anchor_top =
                28.0 + doc.tail_reserve(invoice) + Doc::totals_height(invoice, compact_total);
            let top = if totals_only_page {
                natural_top
            } else {
                natural_top.min(anchor_top)
            };
            let total_bottom = doc.total_overview(invoice, items, top, compact_total);

            // Payment details sit directly below the total. Bank details are
            // shown here only, so they are not repeated in the footer.
            let total_gap = if compact_total { 2.5 } else { 4.0 };
            let payment_bottom = if profile.professional {
                Some(doc.payment_details(invoice, total_bottom - total_gap))
            } else {
                doc.te_vergoeden(
                    invoice,
                    total_bottom - if compact_total { 2.5 } else { 5.0 },
                );
                None
            };

            // Only the professional variant may print a user-provided note or
            // footer. Personal statements have no default thank-you line.
            let mut note_y = match payment_bottom {
                Some(bottom) => bottom - 7.0,
                None => total_bottom - 9.5,
            };
            let note = invoice.notes.trim();
            if profile.professional && !note.is_empty() {
                doc.text(doc.t("Toelichting", "Notes"), 6.8, MARGIN, note_y, Ink::MUTED, true);
                note_y -= 5.8;
                let last = doc.draw_lines(note, 7.5, MARGIN, note_y, Ink::TEXT, false, CONTENT_W, 4.6);
                note_y = last - 4.6 - 2.2;
            }
            let footer_note = profile.company_footer.trim();
            if profile.professional && !footer_note.is_empty() {
                doc.draw_lines(footer_note, 7.2, MARGIN, note_y, Ink::MUTED, false, CONTENT_W, 4.4);
            }
        }

        doc.footer(invoice);
        let _ = doc.page;
    }

    if total_pages == 0 {
        doc.footer(invoice);
    }

    let file = File::create(&target).map_err(|e| format!("De PDF kon niet worden gemaakt: {e}"))?;
    let saved = doc
        .pdf
        .save(&mut BufWriter::new(file))
        .map_err(|e| format!("De PDF kon niet worden opgeslagen: {e}"));
    format::set_context(previous_format.lang, previous_format.currency);
    saved?;
    Ok(target)
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    fn item(position: i64, name: &str, grams: f64, cents: i64) -> InvoiceItem {
        let shots = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("docs")
            .join("screenshots");
        let shot = match position % 4 {
            1 => "dashboard.png",
            2 => "import.png",
            3 => "statements.png",
            _ => "statement-pdf.png",
        };
        let second_color = if position % 3 == 0 { "" } else { "#000000" };
        let filaments = serde_json::json!([
            {
                "brand": "Bambu Lab",
                "type": "PLA Matte",
                "color": "#FFFFFF",
                "grams": 110.0,
                "price_per_kg_cents": 1999,
                "material_cost_cents": 220,
                "price_set": true
            },
            {
                "brand": "Bambu Lab",
                "type": "PLA Basic",
                "color": second_color,
                "grams": 1.4,
                "price_per_kg_cents": 1999,
                "material_cost_cents": 3,
                "price_set": true
            }
        ]);
        InvoiceItem {
            position,
            quantity: if position % 2 == 0 { 2 } else { 1 },
            print_name: name.to_string(),
            project_name: "Enclosure".to_string(),
            printer_model: "Bambu Lab P1S".to_string(),
            filament_summary: "Bambu Lab PLA Basic · Black · 1.75 mm".to_string(),
            filaments_json: filaments.to_string(),
            total_grams: grams,
            print_time_seconds: 10260,
            material_cost_cents: cents,
            total_cents: cents + 11,
            thumbnail_path: shots.join(shot).display().to_string(),
            ..Default::default()
        }
    }

    fn sample_invoice(number: &str, count: i64, total: i64) -> Invoice {
        Invoice {
            document_number: number.to_string(),
            invoice_type: if count == 1 {
                "single".to_string()
            } else {
                "combined".to_string()
            },
            created_at: format::now_iso(),
            user_name: "Alex Morgan".to_string(),
            print_count: count,
            total_grams: 141.4,
            total_time_seconds: 10260,
            material_cost_cents: total - 11,
            energy_cost_cents: 11,
            total_cents: total,
            include_electricity: true,
            ..Default::default()
        }
    }

    fn professional_profile() -> PdfProfile {
        PdfProfile {
            professional: true,
            company_name: "Studio North".to_string(),
            company_address: "12 Market Street".to_string(),
            company_postal_code: "2000".to_string(),
            company_city: "Antwerp".to_string(),
            company_country: "Belgium".to_string(),
            company_phone: "+32 3 123 45 67".to_string(),
            company_email: "hello@studionorth.example".to_string(),
            company_website: "www.studionorth.example".to_string(),
            company_vat: "BE0000000000".to_string(),
            company_iban: "BE00 0000 0000 0000".to_string(),
            company_bic: "DEMOBBBB".to_string(),
            company_footer: "Thank you for your business.".to_string(),
        }
    }

    #[test]
    fn render_preview_pdfs() {
        let out = std::env::temp_dir().join("printbill-pdf-preview");
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        let single = vec![item(1, "Desk cable organizer", 141.4, 283)];
        let personal = PdfProfile::default();

        let mut invoice = sample_invoice("PB-2026-006", 1, 294);
        let path = generate(&invoice, &single, &out, Lang::Nl, &personal).unwrap();
        println!("personal-nl: {}", path.display());
        invoice.document_number = "PB-2026-007".to_string();
        let path = generate(&invoice, &single, &out, Lang::En, &personal).unwrap();
        println!("personal-en: {}", path.display());

        // Required visual check set: normal/professional x Dutch/English with
        // several prints and a filament without a colour.
        let multi_items: Vec<InvoiceItem> = vec![
            item(1, "Grid Board PLA", 110.4, 220),
            item(2, "Grid-board PetG", 102.8, 206),
            item(3, "Desk cable organizer", 141.4, 283),
        ];
        let professional_visual = professional_profile();
        for (suffix, lang, prof) in [
            ("normal-nl", Lang::Nl, false),
            ("normal-en", Lang::En, false),
            ("professional-nl", Lang::Nl, true),
            ("professional-en", Lang::En, true),
        ] {
            let mut visual_invoice = sample_invoice(
                match suffix {
                    "normal-nl" => "PB-2026-101",
                    "normal-en" => "PB-2026-102",
                    "professional-nl" => "PB-2026-103",
                    _ => "PB-2026-104",
                },
                3,
                720,
            );
            visual_invoice.print_count = multi_items.iter().map(|i| i.quantity).sum();
            visual_invoice.total_grams = 354.6;
            visual_invoice.total_time_seconds = 10260 * 4;
            visual_invoice.material_cost_cents = 697;
            visual_invoice.energy_cost_cents = 23;
            visual_invoice.include_electricity = true;
            visual_invoice.project_name = "Enclosure".to_string();
            if prof {
                visual_invoice.user_name.clear();
                visual_invoice.customer_type = "private".to_string();
                visual_invoice.customer_first_name = "Alex".to_string();
                visual_invoice.customer_last_name = "Morgan".to_string();
                visual_invoice.customer_address = "12 Church Street".to_string();
                visual_invoice.customer_postal_code = "2000".to_string();
                visual_invoice.customer_city = "Antwerp".to_string();
                visual_invoice.customer_country = "Belgium".to_string();
                visual_invoice.notes = if lang == Lang::Nl {
                    "Geprint in opdracht van de opleiding. Levering na goedkeuring.".to_string()
                } else {
                    "Printed for the design course. Delivery after approval.".to_string()
                };
            }
            let profile = if prof { &professional_visual } else { &personal };
            let path = generate(&visual_invoice, &multi_items, &out, lang, profile).unwrap();
            println!("visual-{suffix}: {}", path.display());
        }

        let professional = professional_profile();
        // Private customer in professional mode.
        let mut private_invoice = sample_invoice("PB-2026-008", 1, 294);
        private_invoice.user_name.clear();
        private_invoice.customer_type = "private".to_string();
        private_invoice.customer_first_name = "Alex".to_string();
        private_invoice.customer_last_name = "Morgan".to_string();
        private_invoice.customer_address = "12 Church Street".to_string();
        private_invoice.customer_postal_code = "2000".to_string();
        private_invoice.customer_city = "Antwerp".to_string();
        private_invoice.customer_country = "Belgium".to_string();
        private_invoice.project_name = "Enclosure".to_string();
        private_invoice.notes =
            "Printed for the design course. Delivery after approval.".to_string();
        let path = generate(&private_invoice, &single, &out, Lang::Nl, &professional).unwrap();
        println!("professional-private-nl: {}", path.display());
        private_invoice.document_number = "PB-2026-009".to_string();
        let path = generate(&private_invoice, &single, &out, Lang::En, &professional).unwrap();
        println!("professional-private-en: {}", path.display());

        // Company customer with a contact person in professional mode.
        let mut company_invoice = private_invoice.clone();
        company_invoice.document_number = "PB-2026-013".to_string();
        company_invoice.customer_type = "company".to_string();
        company_invoice.customer_company_name = "Northwind Products".to_string();
        company_invoice.customer_first_name = "Jamie".to_string();
        company_invoice.customer_last_name = "De Vries".to_string();
        company_invoice.customer_address = "45 Industry Road".to_string();
        company_invoice.customer_postal_code = "9000".to_string();
        company_invoice.customer_city = "Ghent".to_string();
        company_invoice.customer_country = "Belgium".to_string();
        let path = generate(&company_invoice, &single, &out, Lang::Nl, &professional).unwrap();
        println!("professional-company-nl: {}", path.display());
        company_invoice.document_number = "PB-2026-014".to_string();
        let path = generate(&company_invoice, &single, &out, Lang::En, &professional).unwrap();
        println!("professional-company-en: {}", path.display());

        // Old statement with only name / school / class must keep working.
        let mut legacy_invoice = sample_invoice("PB-2026-015", 1, 294);
        legacy_invoice.school = "Demo School".to_string();
        legacy_invoice.class_name = "3D Printing".to_string();
        let path = generate(&legacy_invoice, &single, &out, Lang::Nl, &professional).unwrap();
        println!("professional-legacy-nl: {}", path.display());

        // Personal without optional fields must not show a label for them.
        let mut empty = sample_invoice("PB-2026-010", 1, 294);
        empty.user_name.clear();
        let path = generate(&empty, &single, &out, Lang::Nl, &personal).unwrap();
        println!("personal-empty: {}", path.display());

        // Longer list to check the continuation page and totals panel.
        let many: Vec<InvoiceItem> = (0..7)
            .map(|index| {
                item(
                    index + 1,
                    &format!("Onderdeel {:02}", index + 1),
                    20.0 + index as f64,
                    100,
                )
            })
            .collect();
        let mut multi = sample_invoice("PB-2026-011", 7, 777);
        multi.material_cost_cents = 700;
        multi.energy_cost_cents = 77;
        multi.project_name = "Behuizing".to_string();
        let path = generate(&multi, &many, &out, Lang::Nl, &professional).unwrap();
        println!("professional-multi: {}", path.display());

        let five: Vec<InvoiceItem> = (0..5)
            .map(|index| {
                item(
                    index + 1,
                    &format!("Onderdeel {:02}", index + 1),
                    20.0 + index as f64,
                    100,
                )
            })
            .collect();
        let mut five_invoice = sample_invoice("PB-2026-012", 5, 555);
        five_invoice.material_cost_cents = 500;
        five_invoice.energy_cost_cents = 55;
        five_invoice.project_name = "Behuizing".to_string();
        five_invoice.notes = "Geprint in opdracht van de opleiding. Levering na goedkeuring.".to_string();
        let path = generate(&five_invoice, &five, &out, Lang::Nl, &professional).unwrap();
        println!("professional-five: {}", path.display());

        for (count, number, suffix) in [(2usize, "PB-2026-016", "two"), (4usize, "PB-2026-017", "four"), (6usize, "PB-2026-018", "six")] {
            let list: Vec<InvoiceItem> = (0..count)
                .map(|index| {
                    item(
                        (index + 1) as i64,
                        &format!("Onderdeel {:02}", index + 1),
                        20.0 + index as f64,
                        100,
                    )
                })
                .collect();
            let mut inv = sample_invoice(number, count as i64, 555);
            inv.material_cost_cents = 500;
            inv.energy_cost_cents = 55;
            inv.project_name = "Behuizing".to_string();
            let path = generate(&inv, &list, &out, Lang::Nl, &personal).unwrap();
            println!("personal-{suffix}: {}", path.display());
        }
    }

    #[test]
    fn render_pagination_matrix() {
        let out = std::env::temp_dir().join("printbill-pdf-matrix");
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        let personal = PdfProfile::default();
        let professional = professional_profile();
        let modes = [
            ("personal-en", Lang::En, &personal, false),
            ("business-nl", Lang::Nl, &professional, true),
            ("business-en", Lang::En, &professional, true),
        ];
        for (m, (suffix, lang, profile, is_business)) in modes.iter().enumerate() {
            for count in 1..=6usize {
                let list: Vec<InvoiceItem> = (0..count)
                    .map(|index| {
                        item(
                            (index + 1) as i64,
                            &format!("Part {:02}", index + 1),
                            20.0 + index as f64,
                            100,
                        )
                    })
                    .collect();
                let number = format!("PB-2026-{}{}", 3 + m, count);
                let mut inv = sample_invoice(&number, count as i64, 555);
                inv.material_cost_cents = 500;
                inv.energy_cost_cents = 55;
                inv.project_name = "Enclosure".to_string();
                if *is_business {
                    inv.customer_type = "private".to_string();
                    inv.customer_first_name = "Alex".to_string();
                    inv.customer_last_name = "Morgan".to_string();
                    inv.customer_address = "12 Church Street".to_string();
                    inv.customer_postal_code = "2000".to_string();
                    inv.customer_city = "Antwerp".to_string();
                    inv.customer_country = "Belgium".to_string();
                }
                let path = generate(&inv, &list, &out, *lang, profile).unwrap();
                println!("matrix-{suffix}-{count}: {}", path.display());
            }
        }
    }
}
