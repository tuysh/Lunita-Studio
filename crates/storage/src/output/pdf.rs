//! One Pango layout per paragraph. Cairo embeds the fonts and writes the
//! paginated, searchable result straight into the publication's temporary file.
mod style;

use super::{Book, Fragment, disk, escape, fragments, sqlite};
use cairo::{Context, PdfMetadata, PdfSurface};
use lunita_application::{BookDesign, Failure, Pages, Paper, Result, RunningText};
use lunita_domain::Mark;
use pangocairo::{
    functions::{create_layout, show_layout, show_layout_line},
    pango,
};
use std::{fs::File, sync::Arc};
use style::Style;

const UNIT: f64 = pango::SCALE as f64;
const MM: f64 = 72. / 25.4;

fn size(paper: Paper) -> (f64, f64) {
    match paper {
        Paper::A5 => (148. * MM, 210. * MM),
        Paper::A4 => (210. * MM, 297. * MM),
        Paper::Letter => (612., 792.),
        Paper::Trade => (432., 648.),
    }
}

fn jpeg_surface(image: image::DynamicImage, bytes: Arc<[u8]>) -> Result<cairo::ImageSurface> {
    let (w, h) = (image.width() as i32, image.height() as i32);
    let mut pixels = image.into_rgba8().into_raw();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let [r, g, b, _] = pixel;
        let native = u32::from_be_bytes([0, *r, *g, *b]).to_ne_bytes();
        pixel.copy_from_slice(&native);
    }
    let surface = cairo::ImageSurface::create_for_data(pixels, cairo::Format::Rgb24, w, h, w * 4)
        .map_err(disk)?;
    surface.set_mime_data("image/jpeg", bytes).map_err(disk)?;
    Ok(surface)
}

fn cover(cr: &Context, bytes: &Arc<[u8]>, width: f64, height: f64) -> Result<()> {
    let image = crate::design::decode(bytes, true)?;
    let (w, h) = (image.width(), image.height());
    let surface = jpeg_surface(image, Arc::clone(bytes))?;
    let scale = (width / f64::from(w)).min(height / f64::from(h));
    cr.save().map_err(disk)?;
    cr.translate(
        (width - f64::from(w) * scale) / 2.,
        (height - f64::from(h) * scale) / 2.,
    );
    cr.scale(scale, scale);
    cr.set_source_surface(&surface, 0., 0.).map_err(disk)?;
    cr.paint().map_err(disk)?;
    cr.restore().map_err(disk)?;
    cr.show_page().map_err(disk)
}

struct Printer<'a> {
    cr: Context,
    width: f64,
    height: f64,
    margin: f64,
    y: f64,
    number: usize,
    title: &'a str,
    author: &'a str,
    sample: bool,
    section: &'a str,
    pages: &'a Pages,
    styles: std::collections::BTreeMap<&'static str, Style>,
}

impl Printer<'_> {
    fn layout(&self, style: &Style) -> pango::Layout {
        let layout = create_layout(&self.cr);
        let mut font = pango::FontDescription::new();
        font.set_family(&style.family);
        font.set_absolute_size(style.size * UNIT);
        if style.bold {
            font.set_weight(pango::Weight::Bold);
        }
        if style.italic {
            font.set_style(pango::Style::Italic);
        }
        layout.set_font_description(Some(&font));
        layout.set_width(((self.width - 2. * self.margin) * UNIT) as i32);
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_alignment(style.align);
        layout.set_justify(style.justify);
        layout.set_indent((style.indent * UNIT) as i32);
        layout
    }

    fn ink(&self, color: u32) {
        let channel = |shift: u32| f64::from((color >> shift) & 255) / 255.;
        self.cr.set_source_rgb(channel(16), channel(8), channel(0));
    }

    fn running(&self, name: &str, choice: RunningText, y: f64) {
        let with_number = |s: &str| {
            if s.is_empty() {
                self.number.to_string()
            } else {
                format!("{s}  ·  {}", self.number)
            }
        };
        let value = match choice {
            RunningText::None => return,
            RunningText::Title => self.title.to_owned(),
            RunningText::Author => self.author.to_owned(),
            RunningText::Section => self.section.to_owned(),
            RunningText::Number => self.number.to_string(),
            RunningText::TitleNumber => with_number(self.title),
            RunningText::AuthorNumber => with_number(self.author),
        };
        let style = &self.styles[name];
        let layout = self.layout(style);
        layout.set_single_paragraph_mode(true);
        layout.set_ellipsize(pango::EllipsizeMode::Middle);
        layout.set_text(&value.replace(['\n', '\r', '\0'], " "));
        self.ink(style.color);
        self.cr
            .move_to(self.margin, y - f64::from(layout.size().1) / UNIT / 2.);
        show_layout(&self.cr, &layout);
    }

    fn new_page(&mut self) -> Result<()> {
        if self.number > 0 {
            self.cr.show_page().map_err(disk)?;
        }
        self.number += 1;
        self.running("header", self.pages.header, self.margin / 2.);
        self.running("footer", self.pages.footer, self.height - self.margin / 2.);
        self.y = self.margin;
        Ok(())
    }

    fn picture(&mut self, image: &lunita_domain::Illustration) -> Result<()> {
        let column = self.width - 2. * self.margin;
        let (width, height) = image.fitted_size(column, self.height - 2. * self.margin, 0.75);
        let x = self.margin + image.layout.alignment.offset(column - width);
        let scale = width / f64::from(image.width);
        if self.number == 0 || self.y + height > self.height - self.margin {
            self.new_page()?;
        }
        let surface = match image.format {
            lunita_domain::PictureFormat::Png => {
                cairo::ImageSurface::create_from_png(&mut image.bytes()).map_err(disk)?
            }
            lunita_domain::PictureFormat::Jpeg => {
                let decoded = image::load_from_memory(image.bytes()).map_err(disk)?;
                jpeg_surface(decoded, Arc::from(image.bytes()))?
            }
        };
        self.cr.save().map_err(disk)?;
        self.cr.translate(x, self.y);
        self.cr.scale(scale, scale);
        self.cr.set_source_surface(&surface, 0., 0.).map_err(disk)?;
        self.cr.paint().map_err(disk)?;
        self.cr.restore().map_err(disk)?;
        self.y += height + self.styles["p"].gap;
        Ok(())
    }

    fn block(&mut self, key: &str, markup: &str, first: bool) -> Result<()> {
        let style = &self.styles[key];
        let layout = self.layout(style);
        if first {
            layout.set_indent(0);
        }
        layout.set_markup(markup);
        let (leading, gap, color) = (style.size * style.leading, style.gap, style.color);
        let body = &self.styles["p"];
        let keep = if key == "h2" {
            gap + 2. * body.size * body.leading
        } else {
            0.
        };
        let mut lines = layout.iter();
        let mut left = layout.line_count();
        loop {
            let line = lines.line_readonly().ok_or(Failure::Corrupt)?;
            let (_, rect) = lines.line_extents();
            let natural = f64::from(rect.height()) / UNIT;
            let step = leading.max(natural);
            let baseline = f64::from(lines.baseline() - rect.y()) / UNIT + (step - natural) / 2.;
            // Keep a heading and the start of its text together. Avoid a
            // single line of a paragraph at either side of a page turn.
            let reserve = if keep > 0. && left == layout.line_count() {
                step * f64::from(left) + keep
            } else if left == 2 || (left == layout.line_count() && left > 1) {
                step * 2.
            } else {
                step
            };
            if self.number == 0
                || (self.y > self.margin
                    && self.y + reserve.min(self.height - 2. * self.margin)
                        > self.height - self.margin)
            {
                if self.sample && self.number > 0 {
                    self.y = self.height;
                    return Ok(());
                }
                self.new_page()?;
            }
            self.ink(color);
            self.cr
                .move_to(self.margin + f64::from(rect.x()) / UNIT, self.y + baseline);
            show_layout_line(&self.cr, &line);
            self.y += step;
            left -= 1;
            if !lines.next_line() {
                break;
            }
        }
        self.y += gap;
        Ok(())
    }
}

fn rich(text: &str, style: lunita_domain::Style) -> String {
    let mut out = escape(text).into_owned();
    for (mark, tag) in [
        (Mark::Bold, "b"),
        (Mark::Italic, "i"),
        (Mark::Strike, "s"),
        (Mark::Underline, "u"),
    ] {
        if style.has(mark) {
            out = format!("<{tag}>{out}</{tag}>");
        }
    }
    if style.has(Mark::Highlight) {
        out = format!(r##"<span background="#ffe5a3">{out}</span>"##);
    }
    out
}

pub(crate) fn validate(pages: &Pages) -> Result<()> {
    style::styles(pages)?;
    style::intro(&pages.introduction)?;
    Ok(())
}

pub(crate) fn sample(pages: &Pages, title: &str, author: &str) -> Result<Vec<u8>> {
    let (width, height) = size(pages.paper);
    let scale = 1000. / height;
    let surface =
        cairo::ImageSurface::create(cairo::Format::Rgb24, (width * scale).ceil() as i32, 1000)
            .map_err(disk)?;
    let cr = Context::new(&surface).map_err(disk)?;
    cr.set_source_rgb(1., 1., 1.);
    cr.paint().map_err(disk)?;
    cr.scale(scale, scale);
    let margin = f64::from(pages.margin_mm.clamp(12, 36)) * MM;
    let mut printer = Printer {
        cr,
        width,
        height,
        margin,
        y: margin,
        number: 0,
        title,
        author,
        sample: true,
        pages,
        styles: style::styles(pages)?,
        section: "El faro",
    };
    printer.block("h1", &escape(title), true)?;
    if !author.is_empty() {
        printer.block(".autor", &escape(author), true)?;
    }
    for text in style::intro(&pages.introduction)? {
        printer.block(".intro", &text, true)?;
    }
    printer.y += 12.;
    printer.block("h2", "El faro", true)?;
    printer.block("p","Vera se detuvo al pie de la escalera. La luz del faro cruzó la bahía, iluminó las barcas del puerto y volvió a perderse entre las nubes.",true)?;
    printer.block("p","Era la primera vez que regresaba desde aquella noche. Aún recordaba el crujido de los peldaños de madera y el olor a sal en las paredes.",false)?;
    let mut bytes = Vec::new();
    surface.write_to_png(&mut bytes).map_err(disk)?;
    Ok(bytes)
}

pub(super) fn write(book: &Book<'_>, design: &BookDesign, file: File) -> Result<()> {
    let pages = &design.pages;
    let (width, height) = size(pages.paper);
    let margin = f64::from(pages.margin_mm.clamp(12, 36)) * MM;
    let styles = style::styles(pages)?;
    let intro = style::intro(&pages.introduction)?;
    let pdf = PdfSurface::for_stream(width, height, file).map_err(disk)?;
    pdf.set_metadata(PdfMetadata::Title, &book.title.replace('\0', "�"))
        .map_err(disk)?;
    pdf.set_metadata(PdfMetadata::Author, &book.author.replace('\0', "�"))
        .map_err(disk)?;
    let cr = Context::new(&pdf).map_err(disk)?;
    if let Some(bytes) = &design.cover {
        cover(&cr, bytes, width, height)?;
    }
    let mut printer = Printer {
        cr,
        width,
        height,
        margin,
        y: margin,
        number: 0,
        title: book.title,
        author: book.author,
        sample: false,
        pages,
        styles,
        section: book.sections[0].heading.unwrap_or_default(),
    };
    printer.block("h1", &escape(book.title), true)?;
    if !book.author.is_empty() {
        printer.block(".autor", &escape(book.author), true)?;
    }
    for block in intro {
        printer.block(".intro", &block, true)?;
    }
    for section in &book.sections {
        if let Some(heading) = section.heading {
            printer.section = heading;
            printer.y += 12.;
            printer.block("h2", &escape(heading), true)?;
        } else if section.separator {
            printer.y += 10.;
            printer.block("h2", "*  *  *", true)?;
        }
        let doc = sqlite::read_body(book.db, section.node.id)?;
        if doc.is_empty() {
            continue;
        }
        let mut paragraph = String::new();
        let mut first = true;
        let mut illustrated = false;
        fragments(&doc, |fragment| {
            match fragment {
                Fragment::Break => {
                    if !illustrated || !paragraph.is_empty() {
                        printer
                            .block("p", &paragraph, first)
                            .map_err(std::io::Error::other)?;
                    }
                    paragraph.clear();
                    first = false;
                    illustrated = false;
                }
                Fragment::Picture(image) => {
                    if !paragraph.is_empty() {
                        printer
                            .block("p", &paragraph, first)
                            .map_err(std::io::Error::other)?;
                        paragraph.clear();
                    }
                    printer.picture(image).map_err(std::io::Error::other)?;
                    illustrated = true;
                    first = false;
                }
                Fragment::Text(text, style) => paragraph.push_str(&rich(text, style)),
            }
            Ok(())
        })
        .map_err(disk)?;
        if !illustrated || !paragraph.is_empty() {
            printer.block("p", &paragraph, first)?;
        }
    }
    printer.cr.show_page().map_err(disk)?;
    drop(printer);
    pdf.finish_output_stream().map_err(disk)?;
    pdf.status().map_err(disk)
}
