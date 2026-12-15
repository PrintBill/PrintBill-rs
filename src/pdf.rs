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

    fn contact_line(&self) -> String {
        if !self.professional {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::new();
        let city = format!("{} {}", self.company_postal_code.trim(), self.company_city.trim());
        for value in [
            self.company_address.trim().to_string(),
            city.trim().to_string(),
            self.company_country.trim().to_string(),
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
        if !self.company_iban.trim().is_empty() {
            parts.push(format!("IBAN {}", self.company_iban.trim()));
        }
        if !self.company_bic.trim().is_empty() {
            parts.push(format!("BIC {}", self.company_bic.trim()));
        }
        if !self.company_vat.trim().is_empty() {
            parts.push(format!("VAT/KvK {}", self.company_vat.trim()));
        }
        if !self.company_footer.trim().is_empty() {
            parts.push(self.company_footer.trim().to_string());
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
            self.header_strip(invoice, true);
            self.footer(invoice);
        }
    }

    fn header_strip(&self, invoice: &Invoice, compact: bool) {
        let height = if compact { 24.0 } else { 42.0 };
        self.rect(0.0, PAGE_H - height, PAGE_W, height, Ink::NAVY);
        self.rect(0.0, PAGE_H - height, PAGE_W, 1.8, Ink::ACCENT);
        self.rect(0.0, PAGE_H - height - 0.8, PAGE_W, 0.8, Ink::CYAN);
        let title = self.profile.company_title("PrintBill");
        self.text(&title, if compact { 14.0 } else { 20.0 }, MARGIN, PAGE_H - if compact { 15.0 } else { 18.0 }, Ink::WHITE, true);
        if !compact {
            self.text(
                self.t("KOSTENAFREKENING", "COST STATEMENT"),
                8.0,
                MARGIN,
                PAGE_H - 26.0,
                (0.75, 0.87, 0.86),
                false,
            );
            let contact = self.profile.contact_line();
            if !contact.is_empty() {
                let line = truncate(&contact, 96);
                self.text(&line, 6.2, MARGIN, PAGE_H - 33.0, (0.72, 0.84, 0.83), false);
            }
            self.right(&invoice.document_number, 12.0, RIGHT, PAGE_H - 19.0, Ink::WHITE, true);
            self.right(
                &format::date(&invoice.created_at),
                9.0,
                RIGHT,
                PAGE_H - 26.5,
                (0.75, 0.87, 0.86),
                false,
            );
        } else {
            self.right(&invoice.document_number, 9.5, RIGHT, PAGE_H - 15.0, Ink::WHITE, true);
        }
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
            self.text(&truncate(&bank, 120), 6.0, MARGIN, 5.6, Ink::MUTED, false);
        }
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
            doc.header_strip(invoice, false);
        }
        let mut y = if index == 0 { 232.0 } else { 246.0 };
        if index == 0 {
            let mut line = 0.0;
            if profile.professional {
                doc.text(doc.t("AFGEREKEND AAN", "BILLED TO"), 7.0, MARGIN, y, Ink::MUTED, true);
                let name = if invoice.user_name.trim().is_empty() {
                    doc.t("Geen naam opgegeven", "No name given").to_string()
                } else {
                    invoice.user_name.clone()
                };
                doc.text(&name, 12.0, MARGIN, y - 7.0, Ink::NAVY, true);
                line = y - 14.0;
                if !invoice.school.trim().is_empty() {
                    doc.text(&invoice.school, 8.5, MARGIN, line, Ink::TEXT, false);
                    line -= 5.0;
                }
                if !invoice.class_name.trim().is_empty() {
                    doc.text(&invoice.class_name, 8.5, MARGIN, line, Ink::TEXT, false);
                    line -= 5.0;
                }
                if !invoice.project_name.trim().is_empty() {
                    doc.text(
                        &format!("{}: {}", doc.t("Project", "Project"), invoice.project_name),
                        8.5,
                        MARGIN,
                        line,
                        Ink::TEXT,
                        false,
                    );
                }
            }

            // Meta card
            let card_w = 62.0;
            let card_x = RIGHT - card_w;
            doc.rect(card_x, y - 38.0, card_w, 42.0, Ink::LIGHT);
            doc.rect(card_x, y - 38.0, 2.2, 42.0, Ink::ACCENT);
            let label = |text: &str, ly: f32| doc.text(text, 6.5, card_x + 7.0, ly, Ink::MUTED, true);
            let value = |text: &str, ly: f32| doc.right(text, 8.5, card_x + card_w - 6.0, ly, Ink::TEXT, false);
            label(doc.t("DOCUMENT", "DOCUMENT"), y - 4.0);
            value(&invoice.document_number, y - 4.0);
            label(doc.t("DATUM", "DATE"), y - 12.0);
            value(&format::date(&invoice.created_at), y - 12.0);
            label(doc.t("PRINTS", "PRINTS"), y - 20.0);
            value(&invoice.print_count.to_string(), y - 20.0);
            label(doc.t("TOTAAL", "TOTAL"), y - 28.0);
            doc.right(&format::money(invoice.total_cents), 9.5, card_x + card_w - 6.0, y - 28.0, Ink::ACCENT, true);

            y -= 52.0;
            doc.text(doc.t("Overzicht", "Overview"), 13.0, MARGIN, y, Ink::NAVY, true);
            y -= 9.0;
            let _ = line;
        } else {
            doc.text(doc.t("Vervolg", "Continued"), 13.0, MARGIN, y, Ink::NAVY, true);
            y -= 10.0;
        }

        // Table header with a preview column
        doc.rect(MARGIN, y - 6.0, CONTENT_W, 10.0, Ink::NAVY);
        doc.text("#", 7.0, MARGIN + 2.0, y - 2.0, Ink::WHITE, true);
        doc.text(doc.t("PREVIEW", "PREVIEW"), 6.2, MARGIN + 27.0, y - 2.0, Ink::WHITE, true);
        doc.text(doc.t("PRINT", "PRINT"), 7.0, MARGIN + 47.0, y - 2.0, Ink::WHITE, true);
        doc.right(doc.t("GEWICHT", "WEIGHT"), 7.0, MARGIN + 116.0, y - 2.0, Ink::WHITE, true);
        doc.right(doc.t("TIJD", "TIME"), 7.0, MARGIN + 142.0, y - 2.0, Ink::WHITE, true);
        doc.right(doc.t("AANTAL", "QTY"), 7.0, MARGIN + 154.0, y - 2.0, Ink::WHITE, true);
        doc.right(doc.t("BEDRAG", "AMOUNT"), 7.0, RIGHT - 3.0, y - 2.0, Ink::WHITE, true);
        y -= 13.0;

        if chunk.is_empty() {
            doc.text(doc.t("Geen prints in deze afrekening.", "No prints in this statement."), 9.0, MARGIN, y, Ink::MUTED, false);
            y -= 10.0;
        }

        for (local, item) in chunk.iter().enumerate() {
            let number = index * PER_PAGE + local + 1;
            if local % 2 == 1 {
                doc.rect(MARGIN, y - ROW_H + 4.0, CONTENT_W, ROW_H, Ink::LIGHT);
            }
            doc.text(&number.to_string(), 8.0, MARGIN + 2.0, y, Ink::MUTED, false);
            doc.rect(MARGIN + 27.0, y - 13.0, 13.0, 13.0, Ink::LIGHT);
            if !doc.thumbnail(&item.thumbnail_path, MARGIN + 27.0, y - 13.0, 13.0) {
                doc.text("3D", 5.5, MARGIN + 31.4, y - 8.2, Ink::MUTED, true);
            }
            let name = if item.print_name.chars().count() > 40 {
                format!("{}...", item.print_name.chars().take(37).collect::<String>())
            } else {
                item.print_name.clone()
            };
            doc.text(&name, 8.5, MARGIN + 45.0, y, Ink::TEXT, true);
            if !item.filament_summary.is_empty() {
                let summary = truncate(&item.filament_summary, 52);
                doc.text(&summary, 6.3, MARGIN + 45.0, y - 4.6, Ink::MUTED, false);
            }
            doc.right(&format::grams(item.total_grams), 8.0, MARGIN + 116.0, y, Ink::TEXT, false);
            let item_time = match doc.lang { Lang::Nl => format::duration(item.print_time_seconds), Lang::En => format::duration_en(item.print_time_seconds) };
            doc.right(&item_time, 8.0, MARGIN + 142.0, y, Ink::TEXT, false);
            doc.right(&item.quantity.to_string(), 8.0, MARGIN + 154.0, y, Ink::TEXT, false);
            doc.right(&format::money(item.total_cents), 8.5, RIGHT - 3.0, y, Ink::NAVY, true);
            y -= ROW_H;
            doc.hline(MARGIN, RIGHT, y + 3.4, 0.3, Ink::BORDER);
        }

        if index + 1 == total_pages {
            y -= 6.0;
            let box_w = 84.0;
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
            let box_h = rows.len() as f32 * 7.0 + 20.0;
            doc.rect(box_x, y - box_h, box_w, box_h, Ink::LIGHT);
            let mut line_y = y - 8.0;
            for (label, amount) in rows.iter() {
                doc.text(label, 8.0, box_x + 7.0, line_y, Ink::MUTED, false);
                doc.right(&format::money(*amount), 8.0, RIGHT - 7.0, line_y, Ink::TEXT, false);
                line_y -= 7.0;
            }
            doc.rect(box_x, line_y - 11.0, box_w, 13.0, Ink::NAVY);
            doc.text(doc.t("Totaal", "Total"), 9.0, box_x + 7.0, line_y - 6.5, Ink::WHITE, true);
            doc.right(&format::money(invoice.total_cents), 11.0, RIGHT - 7.0, line_y - 6.5, Ink::WHITE, true);

            // Notes on the left side of the totals
            let mut note_y = y - 4.0;
            let note = invoice.notes.trim();
            if !note.is_empty() || profile.professional {
                doc.text(doc.t("Toelichting", "Notes"), 7.0, MARGIN, note_y, Ink::MUTED, true);
                note_y -= 6.0;
            }
            if !note.is_empty() {
                let mut line = String::new();
                for word in note.split_whitespace() {
                    if (line.chars().count() + word.chars().count() + 1) > 44 {
                        doc.text(&line, 7.5, MARGIN, note_y, Ink::TEXT, false);
                        note_y -= 4.8;
                        line.clear();
                    }
                    if !line.is_empty() {
                        line.push(' ');
                    }
                    line.push_str(word);
                }
                if !line.is_empty() {
                    doc.text(&line, 7.5, MARGIN, note_y, Ink::TEXT, false);
                }
            } else if profile.professional {
                doc.text(
                    doc.t("Bedankt voor uw opdracht.", "Thank you for your order."),
                    7.5,
                    MARGIN,
                    note_y,
                    Ink::MUTED,
                    false,
                );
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
