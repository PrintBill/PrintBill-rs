//! Invoice PDF. A clean A4 document with a dark header, a print table with a
//! small preview per print, and a clear totals block. In professional mode the
//! company details and the billed-to block are added; personal mode keeps the
//! same layout without those business elements.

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
const PER_PAGE: usize = 5;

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

    fn summary_strip(&self, invoice: &Invoice, top: f32) -> f32 {
        let height = 21.0;
        let bottom = top - height;
        self.rect(MARGIN, bottom, CONTENT_W, height, Ink::LIGHT);
        self.rect(MARGIN, bottom, 2.4, height, Ink::ACCENT);

        let project = invoice.project_name.trim();
        let has_project = !project.is_empty();
        let mut cells: Vec<(&str, String, bool)> = vec![
            (self.t("DOCUMENT", "DOCUMENT"), invoice.document_number.clone(), false),
            (self.t("DATUM", "DATE"), format::date(&invoice.created_at), false),
            (self.t("PRINTS", "PRINTS"), invoice.print_count.to_string(), false),
        ];
        if has_project {
            cells.push((self.t("PROJECT", "PROJECT"), project.to_string(), false));
        }
        cells.push((self.t("TOTAAL", "TOTAL"), format::money(invoice.total_cents), true));

        let widths: Vec<f32> = if has_project {
            vec![40.0, 34.0, 22.0, 40.0, 38.0]
        } else {
            vec![50.0, 42.0, 30.0, 52.0]
        };
        let label_y = top - 7.1;
        let value_y = top - 14.9;
        let mut x = MARGIN;
        for (index, ((label, value, is_total), width)) in
            cells.iter().zip(widths.iter()).enumerate()
        {
            if index > 0 {
                self.rect(x - 0.125, bottom + 5.0, 0.25, height - 10.0, Ink::BORDER);
            }
            let max_text = width - 11.0;
            let value_size = if *is_total { 11.2 } else { 9.8 };
            let value_color = if *is_total { Ink::ACCENT } else { Ink::NAVY };
            self.text(
                &Self::fit(label, 6.4, true, max_text),
                6.4,
                x + 7.0,
                label_y,
                Ink::MUTED,
                true,
            );
            self.text(
                &Self::fit(value, value_size, true, max_text),
                value_size,
                x + 7.0,
                value_y,
                value_color,
                true,
            );
            x += width;
        }
        bottom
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
            Lang::Nl => format!(
                "Te betalen binnen 14 dagen, onder vermelding van factuurnummer {number}."
            ),
            Lang::En => format!(
                "Payable within 14 days, stating invoice number {number}."
            ),
        };
        let due_date = crate::format::parse_datetime(&invoice.created_at)
            .map(|value| (value + chrono::Duration::days(14)).format("%d-%m-%Y").to_string());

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
    let max = 300;
    if image.width() > max || image.height() > max {
        Some(image.thumbnail(max, max))
    } else {
        Some(image)
    }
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
    };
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

    let has_professional_notes = profile.professional
        && (!invoice.notes.trim().is_empty() || !profile.company_footer.trim().is_empty());
    let mut per_page = PER_PAGE;
    if has_professional_notes && items.len() >= 4 && items.len() <= PER_PAGE {
        per_page = items.len() - 1;
    }
    let chunks: Vec<&[InvoiceItem]> = if items.is_empty() {
        vec![&[]]
    } else {
        items.chunks(per_page).collect()
    };
    let total_pages = chunks.len();
    doc.total_pages = total_pages;

    for (index, chunk) in chunks.iter().enumerate() {
        if index > 0 {
            doc.new_page(invoice, true);
        } else {
            doc.header(invoice, false);
        }
        let mut y;
        if index == 0 {
            let body_top = PAGE_H - 46.0;
            let summary_bottom = doc.summary_strip(invoice, body_top);
            let party_top = summary_bottom - 8.5;
            let party_gap = 8.0;
            let party_width = (CONTENT_W - party_gap) / 2.0;
            let recipient_width = party_width;
            let right_col = MARGIN + CONTENT_W - recipient_width;
            let mut last_party: Option<f32> = None;
            if profile.professional {
                last_party = Some(doc.sender_block(party_top, party_width));
                if let Some(recipient_last) =
                    doc.recipient_block(invoice, party_top, right_col, recipient_width, true)
                {
                    last_party = Some(
                        last_party.map_or(recipient_last, |value| value.min(recipient_last)),
                    );
                }
            } else if let Some(recipient_last) =
                doc.recipient_block(invoice, party_top, MARGIN, party_width, false)
            {
                last_party = Some(recipient_last);
            }
            y = match last_party {
                Some(last) => last - 10.0,
                None => summary_bottom - 12.5,
            };
            doc.text(doc.t("Specificatie", "Details"), 12.0, MARGIN, y, Ink::NAVY, true);
            let count = invoice.print_count;
            let unit = if count == 1 {
                doc.t("print", "print")
            } else {
                doc.t("prints", "prints")
            };
            doc.right(&format!("{count} {unit}"), 7.4, RIGHT, y, Ink::MUTED, false);
            y -= 7.0;
        } else {
            y = PAGE_H - 34.0;
            doc.text(doc.t("Vervolg", "Continued"), 12.0, MARGIN, y, Ink::NAVY, true);
            y -= 9.0;
        }

        // Specification table. The preview sits inside the description cell,
        // so the numeric columns stay aligned like a real invoice.
        doc.rect(MARGIN, y - 9.5, CONTENT_W, 9.5, Ink::NAVY);
        doc.text("#", 6.6, MARGIN + 2.5, y - 5.6, Ink::WHITE, true);
        doc.text(
            doc.t("OMSCHRIJVING", "DESCRIPTION"),
            6.4,
            MARGIN + 12.5,
            y - 5.6,
            Ink::WHITE,
            true,
        );
        doc.right(doc.t("GEWICHT", "WEIGHT"), 6.4, MARGIN + 122.0, y - 5.6, Ink::WHITE, true);
        doc.right(doc.t("TIJD", "TIME"), 6.4, MARGIN + 144.0, y - 5.6, Ink::WHITE, true);
        doc.right(doc.t("AANTAL", "QTY"), 6.4, MARGIN + 156.0, y - 5.6, Ink::WHITE, true);
        doc.right(doc.t("BEDRAG", "AMOUNT"), 6.4, RIGHT - 3.0, y - 5.6, Ink::WHITE, true);
        y -= 9.5;

        if chunk.is_empty() {
            doc.text(doc.t("Geen prints in deze afrekening.", "No prints in this statement."), 9.0, MARGIN, y - 8.0, Ink::MUTED, false);
            y -= 15.0;
        }

        for (local, item) in chunk.iter().enumerate() {
            let number = index * per_page + local + 1;
            if local % 2 == 1 {
                doc.rect(MARGIN, y - 15.0, CONTENT_W, 15.0, Ink::LIGHT);
            }
            doc.text(&number.to_string(), 7.6, MARGIN + 2.5, y - 8.4, Ink::MUTED, false);
            doc.rect(MARGIN + 12.5, y - 13.0, 11.0, 11.0, Ink::LIGHT);
            if !doc.thumbnail(&item.thumbnail_path, MARGIN + 12.5, y - 13.0, 11.0) {
                doc.text("3D", 5.2, MARGIN + 16.7, y - 8.2, Ink::MUTED, true);
            }
            let has_summary = !item.filament_summary.is_empty();
            let name = Doc::fit(&item.print_name, 8.3, true, 80.0);
            let name_y = if has_summary { y - 6.3 } else { y - 8.6 };
            doc.text(&name, 8.3, MARGIN + 27.0, name_y, Ink::TEXT, true);
            if has_summary {
                let summary = Doc::fit(&item.filament_summary, 6.4, false, 82.0);
                doc.text(&summary, 6.4, MARGIN + 27.0, y - 10.4, Ink::MUTED, false);
            }
            doc.right(&format::grams(item.total_grams), 7.8, MARGIN + 122.0, y - 8.5, Ink::TEXT, false);
            let item_time = match doc.lang {
                Lang::Nl => format::duration(item.print_time_seconds),
                Lang::En => format::duration_en(item.print_time_seconds),
            };
            doc.right(&item_time, 7.8, MARGIN + 144.0, y - 8.5, Ink::TEXT, false);
            doc.right(&item.quantity.to_string(), 7.8, MARGIN + 156.0, y - 8.5, Ink::TEXT, false);
            doc.right(&format::money(item.total_cents), 8.3, RIGHT - 3.0, y - 8.6, Ink::NAVY, true);
            doc.hline(MARGIN, RIGHT, y - 15.0, 0.3, Ink::BORDER);
            y -= 15.0;
        }

        if index + 1 == total_pages {
            y -= 8.0;
            let mut rows: Vec<(&str, i64)> = Vec::new();
            rows.push((doc.t("Materialen", "Materials"), invoice.material_cost_cents));
            if invoice.include_electricity {
                rows.push((doc.t("Elektriciteit", "Electricity"), invoice.energy_cost_cents));
            }
            if invoice.include_machine {
                rows.push((doc.t("Machine", "Machine"), invoice.machine_cost_cents));
            }
            if invoice.include_extra {
                rows.push((doc.t("Overige kosten", "Other costs"), invoice.extra_cost_cents));
            }
            let row_h = 8.0;
            let top_pad = 2.5;
            let bottom_pad = 1.0;
            let total_h = 14.0;
            let panel_h = top_pad + rows.len() as f32 * row_h + bottom_pad + total_h;
            let total_bottom = y - panel_h;
            doc.rect(MARGIN, total_bottom, CONTENT_W, panel_h, Ink::LIGHT);
            for (row_index, (label, amount)) in rows.iter().enumerate() {
                let row_top = y - top_pad - row_index as f32 * row_h;
                let baseline = row_top - 5.0;
                doc.text(label, 8.2, MARGIN + 8.0, baseline, Ink::MUTED, false);
                doc.right(&format::money(*amount), 8.6, RIGHT - 8.0, baseline, Ink::TEXT, true);
                if row_index + 1 < rows.len() {
                    doc.hline(MARGIN + 8.0, RIGHT - 8.0, row_top - row_h, 0.25, Ink::BORDER);
                }
            }
            doc.rect(MARGIN, total_bottom, CONTENT_W, total_h, Ink::NAVY);
            doc.text(doc.t("Totaal", "Total"), 9.5, MARGIN + 8.0, total_bottom + 5.7, Ink::WHITE, true);
            doc.right(
                &format::money(invoice.total_cents),
                12.0,
                RIGHT - 8.0,
                total_bottom + 5.5,
                Ink::WHITE,
                true,
            );

            // Payment details sit directly below the total. Bank details are
            // shown here only, so they are not repeated in the footer.
            let payment_bottom = if profile.professional {
                Some(doc.payment_details(invoice, total_bottom - 4.0))
            } else {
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
    doc.pdf
        .save(&mut BufWriter::new(file))
        .map_err(|e| format!("De PDF kon niet worden opgeslagen: {e}"))?;
    Ok(target)
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    fn item(position: i64, name: &str, grams: f64, cents: i64) -> InvoiceItem {
        InvoiceItem {
            position,
            quantity: 1,
            print_name: name.to_string(),
            project_name: "Behuizing".to_string(),
            printer_model: "Bambu Lab P1S".to_string(),
            filament_summary: "Bambu Lab PLA Basic · Zwart · 1,75 mm".to_string(),
            total_grams: grams,
            print_time_seconds: 10260,
            material_cost_cents: cents,
            total_cents: cents + 11,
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
            user_name: "Sander Van Praet".to_string(),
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
            company_name: "Studio Voorbeeld BV".to_string(),
            company_address: "Marktstraat 1".to_string(),
            company_postal_code: "2000".to_string(),
            company_city: "Antwerpen".to_string(),
            company_country: "België".to_string(),
            company_phone: "+32 3 123 45 67".to_string(),
            company_email: "factuur@voorbeeld.be".to_string(),
            company_website: "www.voorbeeld.be".to_string(),
            company_vat: "BE0123456789".to_string(),
            company_iban: "BE68 5390 0754 7034".to_string(),
            company_bic: "GEBABEBB".to_string(),
            company_footer: "Bedankt voor je vertrouwen.".to_string(),
        }
    }

    #[test]
    fn render_preview_pdfs() {
        let out = std::env::temp_dir().join("printbill-pdf-preview");
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        let single = vec![item(1, "Envelope Base.stl", 141.4, 283)];
        let personal = PdfProfile::default();

        let mut invoice = sample_invoice("PB-2026-006", 1, 294);
        let path = generate(&invoice, &single, &out, Lang::Nl, &personal).unwrap();
        println!("personal-nl: {}", path.display());
        invoice.document_number = "PB-2026-007".to_string();
        let path = generate(&invoice, &single, &out, Lang::En, &personal).unwrap();
        println!("personal-en: {}", path.display());

        let professional = professional_profile();
        // Private customer in professional mode.
        let mut private_invoice = sample_invoice("PB-2026-008", 1, 294);
        private_invoice.user_name.clear();
        private_invoice.customer_type = "private".to_string();
        private_invoice.customer_first_name = "Sander".to_string();
        private_invoice.customer_last_name = "Van Praet".to_string();
        private_invoice.customer_address = "Kerkstraat 12".to_string();
        private_invoice.customer_postal_code = "2000".to_string();
        private_invoice.customer_city = "Antwerpen".to_string();
        private_invoice.customer_country = "België".to_string();
        private_invoice.project_name = "Behuizing".to_string();
        private_invoice.notes =
            "Geprint in opdracht van de opleiding. Levering na goedkeuring.".to_string();
        let path = generate(&private_invoice, &single, &out, Lang::Nl, &professional).unwrap();
        println!("professional-private-nl: {}", path.display());
        private_invoice.document_number = "PB-2026-009".to_string();
        let path = generate(&private_invoice, &single, &out, Lang::En, &professional).unwrap();
        println!("professional-private-en: {}", path.display());

        // Company customer with a contact person in professional mode.
        let mut company_invoice = private_invoice.clone();
        company_invoice.document_number = "PB-2026-013".to_string();
        company_invoice.customer_type = "company".to_string();
        company_invoice.customer_company_name = "Voorbeeld Producties BV".to_string();
        company_invoice.customer_first_name = "Elke".to_string();
        company_invoice.customer_last_name = "De Vries".to_string();
        company_invoice.customer_address = "Industrieweg 45 bus 3".to_string();
        company_invoice.customer_postal_code = "9000".to_string();
        company_invoice.customer_city = "Gent".to_string();
        company_invoice.customer_country = "België".to_string();
        let path = generate(&company_invoice, &single, &out, Lang::Nl, &professional).unwrap();
        println!("professional-company-nl: {}", path.display());
        company_invoice.document_number = "PB-2026-014".to_string();
        let path = generate(&company_invoice, &single, &out, Lang::En, &professional).unwrap();
        println!("professional-company-en: {}", path.display());

        // Old statement with only name / school / class must keep working.
        let mut legacy_invoice = sample_invoice("PB-2026-015", 1, 294);
        legacy_invoice.school = "Hogeschool PXL".to_string();
        legacy_invoice.class_name = "3D-printen".to_string();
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
    }
}
