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
const ROW_H: f32 = 16.5;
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

    fn contact_line(&self) -> String {
        if !self.professional {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::new();
        for value in [
            self.company_phone.trim().to_string(),
            self.company_email.trim().to_string(),
            self.company_website.trim().to_string(),
        ] {
            if !value.is_empty() {
                parts.push(value);
            }
        }
        parts.join("  \u{00b7}  ")
    }

    fn bank_line(&self) -> String {
        if !self.professional {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::new();
        if !self.company_vat.trim().is_empty() {
            parts.push(format!("VAT/KvK {}", self.company_vat.trim()));
        }
        if !self.company_iban.trim().is_empty() {
            parts.push(format!("IBAN {}", self.company_iban.trim()));
        }
        if !self.company_bic.trim().is_empty() {
            parts.push(format!("BIC {}", self.company_bic.trim()));
        }
        parts.join("  \u{00b7}  ")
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
        let bank = self.profile.bank_line();
        if !bank.is_empty() {
            self.text(&truncate(&bank, 120), 5.9, MARGIN, 5.8, Ink::MUTED, false);
        }
    }

    fn sender_block(&self, top: f32) -> f32 {
        let mut y = top;
        self.text(self.t("VAN", "FROM"), 6.6, MARGIN, y, Ink::MUTED, true);
        y -= 5.4;
        let name = self.profile.company_title("PrintBill");
        self.text(&truncate(&name, 40), 10.6, MARGIN, y, Ink::NAVY, true);
        y -= 5.2;
        for line in self.profile.address_lines() {
            self.text(&truncate(&line, 42), 8.0, MARGIN, y, Ink::TEXT, false);
            y -= 4.4;
        }
        let contact = self.profile.contact_line();
        if !contact.is_empty() {
            self.text(&truncate(&contact, 90), 7.2, MARGIN, y, Ink::MUTED, false);
            y -= 4.2;
        }
        let bank = self.profile.bank_line();
        if !bank.is_empty() {
            self.text(&truncate(&bank, 100), 7.0, MARGIN, y, Ink::MUTED, false);
            y -= 4.2;
        }
        y
    }

    fn recipient_block(&self, invoice: &Invoice, top: f32, professional: bool) -> f32 {
        let has_recipient = !invoice.user_name.trim().is_empty()
            || !invoice.school.trim().is_empty()
            || !invoice.class_name.trim().is_empty()
            || !invoice.project_name.trim().is_empty();
        if !has_recipient {
            return top;
        }
        let mut y = top;
        let heading = if professional {
            self.t("FACTUUR AAN", "BILLED TO")
        } else {
            self.t("VOOR", "PREPARED FOR")
        };
        self.text(heading, 6.6, MARGIN, y, Ink::MUTED, true);
        y -= 5.4;
        if !invoice.user_name.trim().is_empty() {
            self.text(&truncate(invoice.user_name.trim(), 40), 10.6, MARGIN, y, Ink::NAVY, true);
            y -= 5.2;
        }
        if !invoice.school.trim().is_empty() {
            self.text(&truncate(invoice.school.trim(), 48), 8.2, MARGIN, y, Ink::TEXT, false);
            y -= 4.4;
        }
        if !invoice.class_name.trim().is_empty() {
            self.text(&truncate(invoice.class_name.trim(), 48), 8.2, MARGIN, y, Ink::TEXT, false);
            y -= 4.4;
        }
        if !invoice.project_name.trim().is_empty() {
            self.text(
                &truncate(
                    &format!("{}: {}", self.t("Project", "Project"), invoice.project_name.trim()),
                    50,
                ),
                7.4,
                MARGIN,
                y,
                Ink::MUTED,
                false,
            );
            y -= 4.0;
        }
        y
    }

    fn meta_card(&self, invoice: &Invoice, top: f32) -> f32 {
        let width = 64.0;
        let x = RIGHT - width;
        let has_project = !invoice.project_name.trim().is_empty();
        let rows = if has_project { 5 } else { 4 };
        let height = rows as f32 * 7.0 + 8.0;
        self.rect(x, top - height, width, height, Ink::LIGHT);
        self.rect(x, top - height, 2.2, height, Ink::ACCENT);
        let mut y = top - 7.5;
        let label = |text: &str, y: f32| self.text(text, 6.4, x + 7.0, y, Ink::MUTED, true);
        let value = |text: &str, y: f32| self.right(text, 8.2, x + width - 6.0, y, Ink::TEXT, false);
        label(self.t("DOCUMENT", "DOCUMENT"), y);
        value(&invoice.document_number, y);
        y -= 7.0;
        label(self.t("DATUM", "DATE"), y);
        value(&format::date(&invoice.created_at), y);
        y -= 7.0;
        label(self.t("PRINTS", "PRINTS"), y);
        value(&invoice.print_count.to_string(), y);
        y -= 7.0;
        if has_project {
            label(self.t("PROJECT", "PROJECT"), y);
            value(&truncate(invoice.project_name.trim(), 22), y);
            y -= 7.0;
        }
        label(self.t("TOTAAL", "TOTAL"), y);
        self.right(
            &format::money(invoice.total_cents),
            9.5,
            x + width - 6.0,
            y,
            Ink::ACCENT,
            true,
        );
        top - height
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

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() > max {
        format!("{}...", value.chars().take(max.saturating_sub(3)).collect::<String>())
    } else {
        value.to_string()
    }
}

fn wrap_words(value: &str, max: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in value.split_whitespace() {
        if !line.is_empty() && line.chars().count() + word.chars().count() + 1 > max {
            lines.push(line);
            line = String::new();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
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
    let slug = if invoice.user_name.trim().is_empty() {
        String::new()
    } else {
        format!("_{}", format::slugify(&invoice.user_name))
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

    let chunks: Vec<&[InvoiceItem]> = if items.is_empty() {
        vec![&[]]
    } else {
        items.chunks(PER_PAGE).collect()
    };
    let total_pages = chunks.len();
    doc.total_pages = total_pages;

    for (index, chunk) in chunks.iter().enumerate() {
        if index > 0 {
            doc.new_page(invoice, true);
        } else {
            doc.header(invoice, false);
        }
        let body_top = PAGE_H - 46.0;
        let mut y;
        if index == 0 {
            let meta_bottom = doc.meta_card(invoice, body_top);
            let mut left_y = body_top;
            if profile.professional {
                left_y = doc.sender_block(left_y);
                left_y -= 7.0;
            }
            left_y = doc.recipient_block(invoice, left_y, profile.professional);
            y = left_y.min(meta_bottom) - 10.0;
            doc.text(doc.t("Specificatie", "Details"), 12.0, MARGIN, y, Ink::NAVY, true);
            doc.right(
                &format!(
                    "{} {}",
                    invoice.print_count,
                    doc.t("prints", "prints")
                ),
                7.4,
                RIGHT,
                y,
                Ink::MUTED,
                false,
            );
            y -= 7.0;
        } else {
            y = PAGE_H - 34.0;
            doc.text(doc.t("Vervolg", "Continued"), 12.0, MARGIN, y, Ink::NAVY, true);
            y -= 9.0;
        }

        // Specification table. The preview sits inside the description cell,
        // so the numeric columns stay aligned like a real invoice.
        doc.rect(MARGIN, y - 9.5, CONTENT_W, 9.5, Ink::NAVY);
        doc.text("#", 6.6, MARGIN + 2.5, y - 6.2, Ink::WHITE, true);
        doc.text(
            doc.t("OMSCHRIJVING", "DESCRIPTION"),
            6.4,
            MARGIN + 12.5,
            y - 6.2,
            Ink::WHITE,
            true,
        );
        doc.right(doc.t("GEWICHT", "WEIGHT"), 6.4, MARGIN + 122.0, y - 6.2, Ink::WHITE, true);
        doc.right(doc.t("TIJD", "TIME"), 6.4, MARGIN + 144.0, y - 6.2, Ink::WHITE, true);
        doc.right(doc.t("AANTAL", "QTY"), 6.4, MARGIN + 156.0, y - 6.2, Ink::WHITE, true);
        doc.right(doc.t("BEDRAG", "AMOUNT"), 6.4, RIGHT - 3.0, y - 6.2, Ink::WHITE, true);
        y -= 9.5;

        if chunk.is_empty() {
            doc.text(doc.t("Geen prints in deze afrekening.", "No prints in this statement."), 9.0, MARGIN, y, Ink::MUTED, false);
            y -= 10.0;
        }

        for (local, item) in chunk.iter().enumerate() {
            let number = index * PER_PAGE + local + 1;
            if local % 2 == 1 {
                doc.rect(MARGIN, y - 15.0, CONTENT_W, 15.0, Ink::LIGHT);
            }
            doc.text(&number.to_string(), 7.6, MARGIN + 2.5, y - 5.2, Ink::MUTED, false);
            doc.rect(MARGIN + 12.5, y - 13.6, 11.0, 11.0, Ink::LIGHT);
            if !doc.thumbnail(&item.thumbnail_path, MARGIN + 12.5, y - 13.6, 11.0) {
                doc.text("3D", 5.2, MARGIN + 16.6, y - 9.5, Ink::MUTED, true);
            }
            let name = truncate(&item.print_name, 52);
            let mut name_size = 8.3;
            while name_size > 6.8 && Doc::width(&name, name_size, true) > 78.0 {
                name_size -= 0.2;
            }
            doc.text(&name, name_size, MARGIN + 27.0, y - 5.2, Ink::TEXT, true);
            if !item.filament_summary.is_empty() {
                let summary = truncate(&item.filament_summary, 58);
                doc.text(&summary, 6.4, MARGIN + 27.0, y - 9.4, Ink::MUTED, false);
            }
            doc.right(&format::grams(item.total_grams), 7.8, MARGIN + 122.0, y - 5.2, Ink::TEXT, false);
            let item_time = match doc.lang {
                Lang::Nl => format::duration(item.print_time_seconds),
                Lang::En => format::duration_en(item.print_time_seconds),
            };
            doc.right(&item_time, 7.8, MARGIN + 144.0, y - 5.2, Ink::TEXT, false);
            doc.right(&item.quantity.to_string(), 7.8, MARGIN + 156.0, y - 5.2, Ink::TEXT, false);
            doc.right(&format::money(item.total_cents), 8.3, RIGHT - 3.0, y - 5.2, Ink::NAVY, true);
            doc.hline(MARGIN, RIGHT, y - 15.0, 0.3, Ink::BORDER);
            y -= 15.0;
        }

        if index + 1 == total_pages {
            y -= 8.0;
            let box_w = 82.0;
            let box_x = RIGHT - box_w;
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
            let rows_h = rows.len() as f32 * 6.8;
            let total_h = 13.0;
            let box_h = rows_h + total_h;
            doc.rect(box_x, y - box_h, box_w, box_h, Ink::LIGHT);
            let mut line_y = y - 6.3;
            for (row_index, (label, amount)) in rows.iter().enumerate() {
                doc.text(label, 7.7, box_x + 7.0, line_y, Ink::MUTED, false);
                doc.right(&format::money(*amount), 7.8, RIGHT - 7.0, line_y, Ink::TEXT, false);
                if row_index + 1 < rows.len() {
                    doc.hline(box_x + 7.0, RIGHT - 7.0, line_y - 2.6, 0.2, Ink::BORDER);
                }
                line_y -= 6.8;
            }
            doc.rect(box_x, y - box_h, box_w, total_h, Ink::NAVY);
            doc.text(doc.t("Totaal", "Total"), 9.0, box_x + 7.0, y - box_h + 5.0, Ink::WHITE, true);
            doc.right(
                &format::money(invoice.total_cents),
                10.8,
                RIGHT - 7.0,
                y - box_h + 5.0,
                Ink::WHITE,
                true,
            );

            // Only the professional variant may print a user-provided note or
            // footer. Personal statements have no default thank-you line.
            let mut note_y = y - 5.0;
            let note = invoice.notes.trim();
            if profile.professional && !note.is_empty() {
                doc.text(doc.t("Toelichting", "Notes"), 6.8, MARGIN, note_y, Ink::MUTED, true);
                note_y -= 5.4;
                for line in wrap_words(note, 46) {
                    doc.text(&line, 7.3, MARGIN, note_y, Ink::TEXT, false);
                    note_y -= 4.5;
                }
                note_y -= 1.6;
            }
            let footer_note = profile.company_footer.trim();
            if profile.professional && !footer_note.is_empty() {
                for line in wrap_words(footer_note, 46) {
                    doc.text(&line, 7.0, MARGIN, note_y, Ink::MUTED, false);
                    note_y -= 4.3;
                }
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
            total_cents: cents + 35,
            ..Default::default()
        }
    }

    #[test]
    fn render_preview_pdfs() {
        let out = std::env::temp_dir().join("printbill-pdf-preview");
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        let items = vec![
            item(1, "Envelope Base", 141.4, 294),
            item(2, "Cable clip set (4 stuks)", 18.2, 44),
            item(3, "Behuizing voor temperatuursensor met ventilatiegleuven", 62.5, 130),
        ];
        let mut invoice = Invoice {
            document_number: "PB-2026-005".to_string(),
            invoice_type: "combined".to_string(),
            created_at: format::now_iso(),
            user_name: "Sander van Praet".to_string(),
            school: "Hogeschool PXL".to_string(),
            class_name: "3D-printen".to_string(),
            project_name: "Behuizing".to_string(),
            print_count: 3,
            total_grams: 222.1,
            total_time_seconds: 30780,
            material_cost_cents: 468,
            energy_cost_cents: 26,
            machine_cost_cents: 55,
            extra_cost_cents: 0,
            total_cents: 549,
            notes: "Geprint in opdracht van de opleiding. Levering na goedkeuring.".to_string(),
            include_electricity: true,
            include_machine: true,
            include_extra: false,
            ..Default::default()
        };

        let personal = PdfProfile::default();
        let path = generate(&invoice, &items, &out, Lang::Nl, &personal).unwrap();
        println!("personal: {}", path.display());

        invoice.document_number = "PB-2026-006".to_string();
        let path = generate(&invoice, &items, &out, Lang::En, &personal).unwrap();
        println!("personal-en: {}", path.display());

        invoice.document_number = "PB-2026-007".to_string();
        let professional = PdfProfile {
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
            company_iban: "BE68539007547034".to_string(),
            company_bic: "GEBABEBB".to_string(),
            company_footer: "Betaling binnen 14 dagen op rekening BE68 5390 0754 7034.".to_string(),
        };
        let path = generate(&invoice, &items, &out, Lang::Nl, &professional).unwrap();
        println!("professional: {}", path.display());

        invoice.user_name.clear();
        invoice.school.clear();
        invoice.class_name.clear();
        invoice.project_name.clear();
        invoice.document_number = "PB-2026-008".to_string();
        let path = generate(&invoice, &items, &out, Lang::Nl, &personal).unwrap();
        println!("empty-recipient: {}", path.display());
    }
}
