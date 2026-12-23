//! Branded PDF reports and quote documents. Kept separate from the statement
//! PDF so the existing statement layout and pagination stay untouched.

use std::fs::File;
use std::io::{BufWriter, Cursor};
use std::path::{Path, PathBuf};

use printpdf::path::{PaintMode, WindingOrder};
use printpdf::*;

use crate::format::{self, Currency};
use crate::i18n::Lang;
use crate::models::{Client, Quote};
use crate::pdf::PdfProfile;

const PAGE_W: f32 = 210.0;
const PAGE_H: f32 = 297.0;
const MARGIN: f32 = 18.0;
const RIGHT: f32 = PAGE_W - MARGIN;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN;

#[derive(Clone, Debug, Default)]
pub struct ReportSection {
    pub heading: String,
    pub columns: Vec<String>,
    pub widths: Vec<f32>,
    pub rows: Vec<Vec<String>>,
    pub footer: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct ReportDocument {
    pub title: String,
    pub subtitle: String,
    pub meta: Vec<(String, String)>,
    pub sections: Vec<ReportSection>,
    pub note: String,
}

fn rgb(color: (f32, f32, f32)) -> Color {
    Color::Rgb(Rgb::new(color.0, color.1, color.2, None))
}

struct Pdf {
    doc: PdfDocumentReference,
    regular: IndirectFontRef,
    bold: IndirectFontRef,
    layer: PdfLayerReference,
    page: usize,
    lang: Lang,
}

impl Pdf {
    fn new(title: &str, lang: Lang) -> Result<Self, String> {
        let (doc, page, layer) = PdfDocument::new(title, Mm(PAGE_W), Mm(PAGE_H), "Content");
        let regular = doc
            .add_external_font(Cursor::new(&include_bytes!("../assets/fonts/DejaVuSans.ttf")[..]))
            .map_err(|e| e.to_string())?;
        let bold = doc
            .add_external_font(Cursor::new(&include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf")[..]))
            .map_err(|e| e.to_string())?;
        let layer = doc.get_page(page).get_layer(layer);
        Ok(Self { doc, regular, bold, layer, page: 1, lang })
    }

    fn new_page(&mut self) {
        let (page, layer) = self.doc.add_page(Mm(PAGE_W), Mm(PAGE_H), "Content");
        self.layer = self.doc.get_page(page).get_layer(layer);
        self.page += 1;
        let _ = self.lang;
    }

    fn text(&self, text: &str, size: f32, x: f32, y: f32, color: (f32, f32, f32), bold: bool) {
        self.layer.set_fill_color(rgb(color));
        let font = if bold { &self.bold } else { &self.regular };
        self.layer.use_text(text, size, Mm(x), Mm(y), font);
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, fill: (f32, f32, f32)) {
        self.layer.set_fill_color(rgb(fill));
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

    fn hline(&self, x1: f32, x2: f32, y: f32, color: (f32, f32, f32)) {
        self.layer.set_outline_color(rgb(color));
        self.layer.set_outline_thickness(0.4);
        self.layer.add_line(Line {
            points: vec![(Point::new(Mm(x1), Mm(y)), false), (Point::new(Mm(x2), Mm(y)), false)],
            is_closed: false,
        });
    }

    fn measure(text: &str, size: f32, bold: bool) -> f32 {
        text.chars().map(|c| if c.is_uppercase() { 0.72 } else { 0.53 }).sum::<f32>() * size * 0.352_778 * if bold { 1.04 } else { 1.0 }
    }

    fn fit(text: &str, size: f32, bold: bool, max_w: f32) -> String {
        let mut out = text.to_string();
        let width = |s: &str| -> f32 { Self::measure(s, size, bold) };
        if width(&out) <= max_w {
            return out;
        }
        while !out.is_empty() && width(&format!("{out}...")) > max_w {
            out.pop();
        }
        format!("{}...", out.trim_end())
    }

    fn header(&self, title: &str, subtitle: &str) {
        self.rect(0.0, PAGE_H - 3.0, PAGE_W, 3.0, (0.031, 0.071, 0.157));
        if let Some(image) = report_logo() {
            let width = image.width() as f32;
            let height = image.height() as f32;
            let size = 24.0;
            let base_w = width / 300.0 * 25.4;
            let base_h = height / 300.0 * 25.4;
            let scale = (size / base_w).min(size / base_h);
            let offset_x = (size - base_w * scale) / 2.0;
            let offset_y = (size - base_h * scale) / 2.0;
            let img = Image::from_dynamic_image(&image);
            img.add_to_layer(
                self.layer.clone(),
                ImageTransform {
                    translate_x: Some(Mm(MARGIN + offset_x)),
                    translate_y: Some(Mm(PAGE_H - 31.0 + offset_y)),
                    scale_x: Some(scale),
                    scale_y: Some(scale),
                    dpi: Some(300.0),
                    ..Default::default()
                },
            );
        }
        self.text("PrintBill", 15.0, MARGIN + 28.0, PAGE_H - 17.0, (0.031, 0.071, 0.157), true);
        self.text(&Self::fit(title, 16.0, true, 98.0), 16.0, RIGHT - 98.0, PAGE_H - 17.0, (0.031, 0.071, 0.157), true);
        self.text(&Self::fit(subtitle, 8.0, false, 98.0), 8.0, RIGHT - 98.0, PAGE_H - 23.0, (0.40, 0.44, 0.52), false);
        self.hline(MARGIN, RIGHT, PAGE_H - 36.0, (0.855, 0.89, 0.91));
        self.rect(MARGIN, PAGE_H - 37.2, 38.0, 1.2, (0.188, 0.565, 0.973));
        self.rect(MARGIN + 38.0, PAGE_H - 37.2, 12.0, 1.2, (0.22, 0.816, 0.847));
    }

    fn footer(&self) {
        self.hline(MARGIN, RIGHT, 15.0, (0.855, 0.89, 0.91));
        self.text("PrintBill", 7.2, MARGIN, 10.0, (0.40, 0.44, 0.52), true);
        let page = format!("{} {}", self.lang.pick("Pagina", "Page"), self.page);
        self.text(&page, 7.2, RIGHT - 20.0, 10.0, (0.40, 0.44, 0.52), false);
    }

    fn ensure_space(&mut self, y: &mut f32, needed: f32, title: &str, subtitle: &str) {
        if *y - needed < 22.0 {
            self.footer();
            self.new_page();
            self.header(title, subtitle);
            *y = PAGE_H - 46.0;
        }
    }
}

pub fn generate_report_pdf(
    report: &ReportDocument,
    export_dir: &Path,
    file_stem: &str,
    lang: Lang,
    profile: &PdfProfile,
    currency: Currency,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(export_dir).map_err(|e| e.to_string())?;
    let previous = format::context();
    format::set_context(lang, currency);
    let result = (|| {
        let mut pdf = Pdf::new(&report.title, lang)?;
        pdf.header(&report.title, &report.subtitle);
        let mut y = PAGE_H - 47.0;
        let mut first_meta = true;
        for (label, value) in &report.meta {
            if first_meta {
                first_meta = false;
            }
            let line = format!("{}: {}", label, value);
            if y < 26.0 {
                pdf.footer();
                pdf.new_page();
                pdf.header(&report.title, &report.subtitle);
                y = PAGE_H - 47.0;
            }
            pdf.text(&line, 8.5, MARGIN, y, (0.122, 0.161, 0.20), false);
            y -= 5.0;
        }
        if !report.meta.is_empty() {
            y -= 4.0;
        }
        for section in &report.sections {
            pdf.ensure_space(&mut y, 26.0, &report.title, &report.subtitle);
            pdf.text(&section.heading, 11.0, MARGIN, y, (0.031, 0.071, 0.157), true);
            y -= 6.0;
            let total_weight: f32 = section.widths.iter().sum::<f32>().max(0.1);
            if !section.columns.is_empty() {
                let mut x = MARGIN;
                let mut max_x = MARGIN;
                for (index, column) in section.columns.iter().enumerate() {
                    let width = CONTENT_W * section.widths.get(index).copied().unwrap_or(1.0) / total_weight;
                    let label = Pdf::fit(column, 7.0, true, width - 2.0);
                    pdf.text(&label, 7.0, x, y, (0.40, 0.44, 0.52), true);
                    max_x = x + width;
                    x += width;
                }
                let _ = max_x;
                y -= 2.0;
                pdf.hline(MARGIN, RIGHT, y, (0.855, 0.89, 0.91));
                y -= 4.5;
            }
            for row in &section.rows {
                pdf.ensure_space(&mut y, 8.0, &report.title, &report.subtitle);
                let mut x = MARGIN;
                for (index, cell) in row.iter().enumerate() {
                    let width = CONTENT_W * section.widths.get(index).copied().unwrap_or(1.0) / total_weight;
                    let value = Pdf::fit(cell, 7.8, false, width - 2.0);
                    pdf.text(&value, 7.8, x, y, (0.122, 0.161, 0.20), false);
                    x += width;
                }
                y -= 4.8;
            }
            if !section.rows.is_empty() {
                y += 1.0;
            }
            for (label, value) in &section.footer {
                pdf.ensure_space(&mut y, 8.0, &report.title, &report.subtitle);
                let value_w = 42.0;
                let value_fit = Pdf::fit(value, 8.4, true, value_w);
                let value_x = (RIGHT - Pdf::measure(&value_fit, 8.4, true)).max(MARGIN);
                let label_max = (value_x - 4.0 - MARGIN).max(20.0);
                let label_fit = Pdf::fit(label, 8.2, false, label_max);
                let label_x = (value_x - 4.0 - Pdf::measure(&label_fit, 8.2, false)).max(MARGIN);
                pdf.text(&label_fit, 8.2, label_x, y, (0.40, 0.44, 0.52), false);
                pdf.text(&value_fit, 8.4, value_x, y, (0.031, 0.071, 0.157), true);
                y -= 5.2;
            }
            y -= 5.0;
        }
        if !report.note.trim().is_empty() {
            pdf.ensure_space(&mut y, 14.0, &report.title, &report.subtitle);
            for line in report.note.lines() {
                pdf.text(&Pdf::fit(line, 7.8, false, CONTENT_W), 7.8, MARGIN, y, (0.40, 0.44, 0.52), false);
                y -= 4.6;
            }
        }
        let _ = company_footer(profile);
        pdf.footer();
        let mut target = export_dir.join(format!("{file_stem}.pdf"));
        let mut counter = 1;
        while target.exists() {
            target = export_dir.join(format!("{file_stem}_{counter}.pdf"));
            counter += 1;
        }
        let file = File::create(&target).map_err(|e| e.to_string())?;
        pdf.doc.save(&mut BufWriter::new(file)).map_err(|e| e.to_string())?;
        Ok(target)
    })();
    format::set_context(previous.lang, previous.currency);
    result
}

/// Composite the RGBA logo on white, because printpdf writes an invalid soft
/// mask for RGBA images in some viewers.
fn report_logo() -> Option<::image::DynamicImage> {
    let source = ::image::load_from_memory(include_bytes!("../assets/logo.png")).ok()?;
    let rgba = source.thumbnail(600, 600).to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut rgb = ::image::RgbImage::new(width, height);
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let alpha = pixel[3] as u32;
        let blend = |channel: u8| ((channel as u32 * alpha + 255 * (255 - alpha)) / 255) as u8;
        rgb.put_pixel(x, y, ::image::Rgb([blend(pixel[0]), blend(pixel[1]), blend(pixel[2])]));
    }
    Some(::image::DynamicImage::ImageRgb8(rgb))
}

fn company_footer(profile: &PdfProfile) -> String {
    if profile.professional {
        format!("{} {}", profile.company_name, profile.company_footer)
    } else {
        String::new()
    }
}

pub fn generate_quote_pdf(
    quote: &Quote,
    client: Option<&Client>,
    export_dir: &Path,
    lang: Lang,
    profile: &PdfProfile,
    currency: Currency,
) -> Result<PathBuf, String> {
    let previous = format::context();
    format::set_context(lang, currency);
    let (excl, vat, incl) = quote.vat_breakdown();
    let status = quote.status_label(lang);
    let mut meta = vec![
        (lang.pick("Offertenummer", "Quote number").to_string(), quote.quote_number.clone()),
        (lang.pick("Datum", "Date").to_string(), format::date(&quote.quote_date)),
        (lang.pick("Geldig tot", "Valid until").to_string(), format::date(&quote.valid_until)),
        (lang.pick("Status", "Status").to_string(), status.to_string()),
    ];
    if profile.professional && !profile.company_name.trim().is_empty() {
        meta.push((lang.pick("Van", "From").to_string(), profile.company_name.clone()));
    }
    if let Some(client) = client {
        let mut details = vec![client.name.clone()];
        if !client.contact_person.trim().is_empty() {
            details.push(client.contact_person.clone());
        }
        let city = format!("{} {}", client.postal_code.trim(), client.city.trim());
        if !city.trim().is_empty() {
            details.push(city.trim().to_string());
        }
        if !client.country.trim().is_empty() {
            details.push(client.country.clone());
        }
        if !client.vat_number.trim().is_empty() {
            details.push(format!("{}: {}", lang.pick("Btw-nummer", "VAT number"), client.vat_number));
        }
        meta.push((lang.pick("Klant", "Client").to_string(), details.join(", ")));
    }
    let rows: Vec<Vec<String>> = quote
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            vec![
                format!("{}", index + 1),
                item.description.clone(),
                format::quantity_with_unit(item.quantity, &item.unit, lang),
                format::money(item.unit_price_cents),
                format::money(item.line_total_cents()),
            ]
        })
        .collect();
    let mut footer = Vec::new();
    footer.push((lang.pick("Subtotaal", "Subtotal").to_string(), format::money(quote.total_cents)));
    if quote.vat_rate_bp > 0 {
        footer.push((format!("{} ({:.2}%)", lang.pick("Exclusief btw", "Excluding VAT"), quote.vat_rate_bp as f64 / 100.0), format::money(excl)));
        footer.push((format!("{} ({:.2}%)", lang.pick("Btw", "VAT"), quote.vat_rate_bp as f64 / 100.0), format::money(vat)));
        footer.push((lang.pick("Totaal inclusief btw", "Total including VAT").to_string(), format::money(incl)));
    } else {
        footer.push((lang.pick("Totaal", "Total").to_string(), format::money(incl)));
    }
    let report = ReportDocument {
        title: lang.pick("OFFERTE", "QUOTATION").to_string(),
        subtitle: quote.title.clone(),
        meta,
        sections: vec![ReportSection {
            heading: lang.pick("Onderdelen", "Items").to_string(),
            columns: vec![
                "#".to_string(),
                lang.pick("Omschrijving", "Description").to_string(),
                lang.pick("Aantal", "Qty").to_string(),
                lang.pick("Prijs", "Price").to_string(),
                lang.pick("Totaal", "Total").to_string(),
            ],
            widths: vec![0.6, 4.0, 0.8, 1.5, 1.5],
            rows,
            footer,
        }],
        note: format!(
            "{}{}",
            quote.notes.trim(),
            if profile.company_footer.trim().is_empty() {
                String::new()
            } else {
                format!("\n{}", profile.company_footer.trim())
            }
        ),
    };
    let word = match lang {
        Lang::Nl => "Offerte",
        Lang::En => "Quote",
        Lang::Fr => "Devis",
        Lang::De => "Angebot",
        Lang::Es => "Cotizacion",
    };
    let number = format::safe_filename(&quote.quote_number);
    let title_slug = format::slugify(&quote.title);
    let stem = format!("{word}_{number}_{title_slug}");
    let _ = previous;
    generate_report_pdf(&report, export_dir, &stem, lang, profile, currency)
}
