use std::{collections::HashMap, io::Cursor, path::Path};

use anyhow::{Context, Result, ensure};
use barcoders::sym::code128::Code128;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use cosmic_text::{
    Align, Attrs, Buffer, CacheKeyFlags, Color, Family, FontSystem, Metrics, Shaping, Style,
    SwashCache, Weight, Wrap,
};
use image::{DynamicImage, GrayImage, ImageFormat, ImageReader, Luma, RgbaImage};

use crate::document::{
    Alignment, Content, DOTS_PER_MM, Document, MAX_IMAGE_BYTES, MAX_POINTS, MIN_POINTS, Object,
    Orientation, Rect, Rotation, Shape, Symbol, TextLayout,
};

const FONTS: [&[u8]; 4] = [
    include_bytes!("../assets/NotoSans-Regular.ttf"),
    include_bytes!("../assets/NotoSans-Bold.ttf"),
    include_bytes!("../assets/NotoSans-Italic.ttf"),
    include_bytes!("../assets/NotoSans-BoldItalic.ttf"),
];

pub struct Rasterizer {
    fonts: FontSystem,
    glyphs: SwashCache,
    images: HashMap<u64, (std::sync::Arc<str>, RgbaImage)>,
}

pub struct RasterLabel {
    /// Editor orientation, including the nominal tape and margins.
    pub paper: GrayImage,
    /// Nonfatal render diagnostics. Codes in this list block printing.
    pub code_errors: Vec<String>,
}

impl RasterLabel {
    pub fn physical(&self, orientation: Orientation) -> GrayImage {
        match orientation {
            Orientation::Landscape => self.paper.clone(),
            Orientation::Portrait => image::imageops::rotate270(&self.paper),
        }
    }

    pub fn png(&self) -> Result<Vec<u8>> {
        write_png(&self.paper)
    }
}

impl Default for Rasterizer {
    fn default() -> Self {
        let fonts = FontSystem::new_with_fonts(
            FONTS.map(|font| cosmic_text::fontdb::Source::Binary(std::sync::Arc::new(font))),
        );
        Self {
            fonts,
            glyphs: SwashCache::new(),
            images: HashMap::new(),
        }
    }
}

impl Rasterizer {
    pub fn families(&self) -> Vec<String> {
        let mut families = self
            .fonts
            .db()
            .faces()
            .filter_map(|font| font.families.first().map(|(name, _)| name.clone()))
            .collect::<Vec<_>>();
        families.sort_unstable_by_key(|name| name.to_lowercase());
        families.dedup();
        families
    }

    fn text_attrs<'a>(&self, family: &'a str, bold: bool, italic: bool) -> Attrs<'a> {
        let weight = if bold { Weight::BOLD } else { Weight::NORMAL };
        let attrs = Attrs::new().family(Family::Name(family)).weight(weight);
        if !italic {
            return attrs;
        }

        let slanted_face = self
            .fonts
            .db()
            .faces()
            .filter(|face| {
                face.style != Style::Normal
                    && face.stretch == attrs.stretch
                    && face.families.iter().any(|(name, _)| name == family)
            })
            .min_by_key(|face| {
                (
                    face.weight.0.abs_diff(weight.0),
                    face.style != Style::Italic,
                )
            });
        match slanted_face {
            Some(face) => attrs.style(face.style),
            None => attrs.cache_key_flags(CacheKeyFlags::FAKE_ITALIC),
        }
    }

    fn text_buffer(&mut self, content: &Content, frame: Option<PixelRect>) -> Result<Buffer> {
        let Content::Text {
            value,
            family,
            points,
            bold,
            italic,
            align,
            layout,
        } = content
        else {
            anyhow::bail!("Kein Textobjekt.");
        };
        ensure!(
            value.len() <= 8192 && (MIN_POINTS..=MAX_POINTS).contains(points),
            "Text zu lang oder Schriftgröße außerhalb von {MIN_POINTS} bis {MAX_POINTS} pt."
        );
        let font_px = *points * crate::document::DPI / 72.;
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(font_px, font_px * 1.18));
        let (width, height) = match layout {
            TextLayout::Frame if let Some(frame) = frame => {
                (Some(frame.width() as f32), Some(frame.height() as f32))
            }
            TextLayout::Wrapped { width_em } => (Some((width_em * font_px).round().max(1.)), None),
            _ => (None, None),
        };
        buffer.set_wrap(
            &mut self.fonts,
            if width.is_some() {
                Wrap::WordOrGlyph
            } else {
                Wrap::None
            },
        );
        buffer.set_size(&mut self.fonts, width, height);
        let attrs = self.text_attrs(family, *bold, *italic);
        buffer.set_text(&mut self.fonts, value, &attrs, Shaping::Advanced);
        if width.is_none() {
            // Align shorter lines to the longest explicit line, never to a user-sized box.
            let longest = buffer
                .layout_runs()
                .map(|run| run.line_w)
                .fold(1., f32::max);
            buffer.set_size(&mut self.fonts, Some(longest.ceil()), None);
        }
        let align = match align {
            Alignment::Left => Align::Left,
            Alignment::Center => Align::Center,
            Alignment::Right => Align::Right,
        };
        for line in &mut buffer.lines {
            line.set_align(Some(align));
        }
        buffer.shape_until_scroll(&mut self.fonts, false);
        Ok(buffer)
    }

    // Use the same physical glyphs and baselines as Buffer::draw, including
    // bearings, descenders, fallback fonts and italic overhangs.
    fn text_ink(&mut self, buffer: &Buffer) -> Result<PixelRect> {
        let mut ink: Option<PixelRect> = None;
        let limit = (1000. * DOTS_PER_MM) as i32;
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let glyph = glyph.physical((0., 0.), 1.);
                let Some(image) = self.glyphs.get_image(&mut self.fonts, glyph.cache_key) else {
                    continue;
                };
                let p = image.placement;
                if p.width == 0 || p.height == 0 {
                    continue;
                }
                let x = glyph.x + p.left;
                let y = run.line_y as i32 + glyph.y - p.top;
                let b = ink.get_or_insert(PixelRect {
                    x0: x,
                    y0: y,
                    x1: x,
                    y1: y,
                });
                b.x0 = b.x0.min(x);
                b.y0 = b.y0.min(y);
                b.x1 = b.x1.max(x + p.width as i32);
                b.y1 = b.y1.max(y + p.height as i32);
                ensure!(
                    b.width() <= limit && b.height() <= limit,
                    "Text zu groß. Verkleinern Sie die Schrift oder fügen Sie einen Zeilenumbruch ein."
                );
            }
        }
        // Keep whitespace-only text selectable.
        let size = buffer.metrics().font_size.ceil() as i32;
        Ok(ink.unwrap_or(PixelRect {
            x0: 0,
            y0: 0,
            x1: size,
            y1: size,
        }))
    }

    pub fn text_size(&mut self, content: &Content) -> Result<(f32, f32)> {
        let buffer = self.text_buffer(content, None)?;
        let ink = self.text_ink(&buffer)?;
        Ok(ink.size_mm())
    }

    /// Tighten a legacy frame without moving the ink or losing its soft line breaks.
    /// Preserve deliberately cropped legacy objects until the user edits them.
    pub fn fit_legacy_text(&mut self, object: &mut Object) {
        let Content::Text {
            layout: TextLayout::Frame,
            points,
            ..
        } = object.content
        else {
            return;
        };
        let frame = PixelRect::from(object.bounds);
        let width_em = frame.width() as f32 / (points * crate::document::DPI / 72.);
        let mut content = object.content.clone();
        if let Content::Text { layout, .. } = &mut content {
            *layout = TextLayout::Wrapped { width_em };
        }
        let Ok(buffer) = self.text_buffer(&content, None) else {
            return;
        };
        let Ok(ink) = self.text_ink(&buffer) else {
            return;
        };
        if ink.x0 < 0 || ink.y0 < 0 || ink.x1 > frame.width() || ink.y1 > frame.height() {
            return;
        }
        let (w, h) = ink.size_mm();
        let cx = (frame.x0 + ink.x0) as f32 / DOTS_PER_MM + w / 2.;
        let cy = (frame.y0 + ink.y0) as f32 / DOTS_PER_MM + h / 2.;
        let (cx, cy) = object.transform().point(cx, cy);
        object.bounds = Rect {
            x: cx - w / 2.,
            y: cy - h / 2.,
            w,
            h,
        };
        object.content = content;
    }

    pub fn render(&mut self, document: &Document) -> Result<RasterLabel> {
        document.validate()?;
        let (length, width) = document.physical_size_dots();
        let (w, h) = match document.orientation {
            Orientation::Landscape => (length, width),
            Orientation::Portrait => (width, length),
        };
        let mut paper = GrayImage::from_pixel(w, h, Luma([255]));
        let area = PixelRect::from(document.printable()).intersect(PixelRect {
            x0: 0,
            y0: 0,
            x1: w as i32,
            y1: h as i32,
        });
        let mut code_errors = Vec::new();
        self.images
            .retain(|id, _| document.objects.iter().any(|o| o.id == *id));
        for object in document.objects.iter().filter(|o| !o.hidden) {
            let frame = PixelRect::from(object.bounds);
            let rotation = (object.rotation != 0.)
                .then(|| Rotation::new(frame.rect().center(), object.rotation));
            let footprint = frame.project(rotation);
            let mut surface = Surface {
                paper: &mut paper,
                frame,
                clip: area,
                rotation,
            };
            match &object.content {
                Content::Text { layout, .. } => {
                    let buffer = self.text_buffer(&object.content, Some(frame))?;
                    let (left, top) = if *layout == TextLayout::Frame {
                        (frame.x0, frame.y0)
                    } else {
                        let ink = self.text_ink(&buffer)?;
                        (frame.x0 - ink.x0, frame.y0 - ink.y0)
                    };
                    buffer.draw(
                        &mut self.fonts,
                        &mut self.glyphs,
                        Color::rgb(0, 0, 0),
                        |x, y, w, h, c| {
                            if c.a() != 0 {
                                surface.paint(
                                    PixelRect {
                                        x0: x + left,
                                        y0: y + top,
                                        x1: x + left + w as i32,
                                        y1: y + top + h as i32,
                                    },
                                    |_| c.a(),
                                );
                            }
                        },
                    );
                }
                Content::Image { png, .. } => {
                    if self
                        .images
                        .get(&object.id)
                        .is_none_or(|(cached, _)| cached != png)
                    {
                        let bytes = STANDARD
                            .decode(png.as_bytes())
                            .context("Ungültige Bilddaten.")?;
                        ensure!(
                            bytes.len() <= MAX_IMAGE_BYTES,
                            "Das eingebettete Bild ist zu groß."
                        );
                        let source = decode_image(&bytes, Some(ImageFormat::Png))?.into_rgba8();
                        self.images.insert(object.id, (png.clone(), source));
                    }
                    draw_image(&mut surface, frame, &self.images[&object.id].1);
                }
                Content::Shape {
                    shape,
                    stroke_mm,
                    filled,
                } => draw_shape(&mut surface, frame, *shape, *stroke_mm, *filled),
                Content::Symbol(symbol) => draw_symbol(&mut surface, frame, *symbol),
                Content::Barcode(value) => {
                    let result = check_code_area(footprint, area)
                        .and_then(|()| draw_barcode(&mut surface, frame, value));
                    if let Err(error) = result {
                        code_errors.push(format!("Code 128: {error}"));
                    }
                }
                Content::Qr(value) => {
                    let result = check_code_area(footprint, area)
                        .and_then(|()| draw_qr(&mut surface, frame, value));
                    if let Err(error) = result {
                        code_errors.push(format!("QR-Code: {error}"));
                    }
                }
            }
        }
        for pixel in paper.pixels_mut() {
            pixel.0[0] = if pixel.0[0] < 160 { 0 } else { 255 };
        }
        Ok(RasterLabel { paper, code_errors })
    }
}

fn check_code_area(frame: PixelRect, area: PixelRect) -> Result<()> {
    ensure!(
        frame == frame.intersect(area),
        "Der gesamte Code muss innerhalb der Druckfläche liegen."
    );
    Ok(())
}

pub fn import_image(path: &Path) -> Result<Content> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(25 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 25 * 1024 * 1024,
        "Bilddatei darf höchstens 25 MB groß sein."
    );
    let image = decode_image(&bytes, None)?;
    let image = image.thumbnail(1600, 1600);
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png)?;
    let png = png.into_inner();
    ensure!(
        png.len() <= MAX_IMAGE_BYTES,
        "Bild ist nach der Konvertierung zu groß."
    );
    Ok(Content::Image {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
        png: STANDARD.encode(png).into(),
    })
}

fn decode_image(bytes: &[u8], format: Option<ImageFormat>) -> Result<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes));
    if let Some(format) = format {
        reader.set_format(format);
    } else {
        reader = reader.with_guessed_format()?;
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    reader
        .decode()
        .context("Bild konnte nicht geöffnet werden. Unterstützt sind PNG, JPEG, BMP und WebP.")
}

fn write_png(paper: &GrayImage) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    let mut encoder = png::Encoder::new(&mut output, paper.width(), paper.height());
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_pixel_dims(Some(png::PixelDimensions {
        xppu: 14173,
        yppu: 14173,
        unit: png::Unit::Meter,
    }));
    encoder.write_header()?.write_image_data(paper.as_raw())?;
    Ok(output)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PixelRect {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl From<Rect> for PixelRect {
    fn from(rect: Rect) -> Self {
        let dot = |mm: f32| (mm * DOTS_PER_MM).round() as i32;
        Self {
            x0: dot(rect.x),
            y0: dot(rect.y),
            x1: dot(rect.right()),
            y1: dot(rect.bottom()),
        }
    }
}

impl PixelRect {
    fn size_mm(self) -> (f32, f32) {
        (
            (self.width() as f32 / DOTS_PER_MM).max(0.2),
            (self.height() as f32 / DOTS_PER_MM).max(0.2),
        )
    }

    fn rect(self) -> Rect {
        Rect {
            x: self.x0 as f32,
            y: self.y0 as f32,
            w: self.width() as f32,
            h: self.height() as f32,
        }
    }

    fn project(self, rotation: Option<Rotation>) -> Self {
        let Some(rotation) = rotation else {
            return self;
        };
        let bounds = rotation.bounds(self.rect());
        Self {
            x0: bounds.x.floor() as i32,
            y0: bounds.y.floor() as i32,
            x1: bounds.right().ceil() as i32,
            y1: bounds.bottom().ceil() as i32,
        }
    }

    fn width(self) -> i32 {
        self.x1 - self.x0
    }
    fn height(self) -> i32 {
        self.y1 - self.y0
    }
    fn intersect(self, other: Self) -> Self {
        Self {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }
    fn at(self, x: i32, y: i32, w: i32, h: i32) -> Self {
        Self {
            x0: self.x0 + x,
            y0: self.y0 + y,
            x1: self.x0 + x + w,
            y1: self.y0 + y + h,
        }
    }
}

struct Surface<'a> {
    paper: &'a mut GrayImage,
    frame: PixelRect,
    clip: PixelRect,
    rotation: Option<Rotation>,
}

impl Surface<'_> {
    fn visit(&mut self, frame: PixelRect, paint: impl Fn(&mut u8, (i32, i32))) {
        let local = frame.intersect(self.frame);
        if local.width() <= 0 || local.height() <= 0 {
            return;
        }
        let area = local.project(self.rotation).intersect(self.clip);
        let inverse = self.rotation.map(Rotation::inverse);
        // Sample destination pixel centers so diagonal strokes have no forward-mapping holes.
        for y in area.y0..area.y1 {
            for x in area.x0..area.x1 {
                let (sx, sy) = if let Some(inverse) = inverse {
                    let (u, v) = inverse.point(x as f32 + 0.5, y as f32 + 0.5);
                    if !local.rect().contains(u, v) {
                        continue;
                    }
                    (u.floor() as i32, v.floor() as i32)
                } else {
                    (x, y)
                };
                let pixel = self.paper.get_pixel_mut(x as u32, y as u32);
                paint(&mut pixel.0[0], (sx - frame.x0, sy - frame.y0));
            }
        }
    }

    fn paint(&mut self, frame: PixelRect, alpha: impl Fn((i32, i32)) -> u8) {
        self.visit(frame, |pixel, at| {
            let v = alpha(at);
            *pixel = (u16::from(*pixel) * u16::from(255 - v) / 255) as u8;
        });
    }

    fn white(&mut self, frame: PixelRect) {
        self.visit(frame, |pixel, _| *pixel = 255);
    }
}

fn draw_image(surface: &mut Surface<'_>, frame: PixelRect, image: &RgbaImage) {
    let scale = (frame.width() as f32 / image.width() as f32)
        .min(frame.height() as f32 / image.height() as f32);
    let w = (image.width() as f32 * scale).round().max(1.) as i32;
    let h = (image.height() as f32 * scale).round().max(1.) as i32;
    let target = frame.at((frame.width() - w) / 2, (frame.height() - h) / 2, w, h);
    surface.paint(target, |(x, y)| {
        let sx = (((x as f32 + 0.5) * image.width() as f32 / w as f32) - 0.5)
            .clamp(0., image.width() as f32 - 1.);
        let sy = (((y as f32 + 0.5) * image.height() as f32 / h as f32) - 0.5)
            .clamp(0., image.height() as f32 - 1.);
        let ix = sx.floor() as u32;
        let iy = sy.floor() as u32;
        let nx = (ix + 1).min(image.width() - 1);
        let ny = (iy + 1).min(image.height() - 1);
        let coverage = |x, y| {
            let [r, g, b, a] = image.get_pixel(x, y).0.map(f32::from);
            (1. - (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.) * a
        };
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        lerp(
            lerp(coverage(ix, iy), coverage(nx, iy), sx.fract()),
            lerp(coverage(ix, ny), coverage(nx, ny), sx.fract()),
            sy.fract(),
        )
        .round() as u8
    });
}

fn draw_shape(
    surface: &mut Surface<'_>,
    frame: PixelRect,
    shape: Shape,
    stroke_mm: f32,
    filled: bool,
) {
    let stroke = (stroke_mm * DOTS_PER_MM).round().max(1.);
    let w = frame.width() as f32;
    let h = frame.height() as f32;
    surface.paint(frame, |(x, y)| {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let marked = match shape {
            Shape::Rectangle => x.min(w - x).min(y).min(h - y) <= stroke,
            Shape::Ellipse => {
                let de =
                    |rw: f32, rh: f32| ((x - w / 2.) / rw).powi(2) + ((y - h / 2.) / rh).powi(2);
                de(w / 2., h / 2.) <= 1.
                    && (filled
                        || de((w / 2. - stroke).max(0.01), (h / 2. - stroke).max(0.01)) >= 1.)
            }
            Shape::Line => (y - h / 2.).abs() <= stroke / 2.,
        };
        if marked { 255 } else { 0 }
    });
}

fn inside_polygon(x: f32, y: f32, polygon: &[(f32, f32)]) -> bool {
    polygon.iter().zip(polygon.iter().cycle().skip(1)).fold(
        false,
        |inside, (&(ax, ay), &(bx, by))| {
            if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
                !inside
            } else {
                inside
            }
        },
    )
}

fn draw_symbol(surface: &mut Surface<'_>, frame: PixelRect, symbol: Symbol) {
    let polygon: &[(f32, f32)] = match symbol {
        Symbol::Arrow => &[
            (0.05, 0.38),
            (0.59, 0.38),
            (0.59, 0.15),
            (0.95, 0.5),
            (0.59, 0.85),
            (0.59, 0.62),
            (0.05, 0.62),
        ],
        Symbol::Warning => &[(0.5, 0.04), (0.98, 0.94), (0.02, 0.94)],
        Symbol::Check => &[
            (0.03, 0.54),
            (0.18, 0.39),
            (0.38, 0.61),
            (0.82, 0.15),
            (0.97, 0.30),
            (0.38, 0.90),
        ],
        Symbol::Star => &[
            (0.5, 0.01),
            (0.62, 0.36),
            (0.99, 0.36),
            (0.69, 0.58),
            (0.8, 0.95),
            (0.5, 0.72),
            (0.2, 0.95),
            (0.31, 0.58),
            (0.01, 0.36),
            (0.38, 0.36),
        ],
    };
    surface.paint(frame, |(x, y)| {
        let x = (x as f32 + 0.5) / frame.width() as f32;
        let y = (y as f32 + 0.5) / frame.height() as f32;
        let hole = symbol == Symbol::Warning
            && (0.44..0.56).contains(&x)
            && ((0.35..0.66).contains(&y) || (0.73..0.84).contains(&y));
        if !hole && inside_polygon(x, y, polygon) {
            255
        } else {
            0
        }
    });
}

fn draw_barcode(surface: &mut Surface<'_>, frame: PixelRect, value: &str) -> Result<()> {
    // Character set B addresses all supported printable ASCII characters.
    let code = Code128::new(format!("Ɓ{value}"))
        .map_err(|_| anyhow::anyhow!("Ungültiger Code-128-Inhalt."))?;
    let modules = code.encode();
    let quiet = 10;
    let unit = frame.width() / (modules.len() as i32 + 2 * quiet);
    ensure!(
        unit >= 2 && frame.height() >= 28,
        "Objekt für diesen Inhalt vergrößern."
    );
    surface.white(frame);
    let offset = (frame.width() - modules.len() as i32 * unit) / 2;
    for (i, dark) in modules.into_iter().enumerate() {
        if dark == 1 {
            surface.paint(
                frame.at(offset + i as i32 * unit, 0, unit, frame.height()),
                |_| 255,
            );
        }
    }
    Ok(())
}

fn draw_qr(surface: &mut Surface<'_>, frame: PixelRect, value: &str) -> Result<()> {
    let code = qrcode::QrCode::with_error_correction_level(value.as_bytes(), qrcode::EcLevel::M)
        .map_err(|_| anyhow::anyhow!("Der QR-Inhalt ist zu lang."))?;
    let n = code.width() as i32;
    let unit = frame.width().min(frame.height()) / (n + 8);
    ensure!(unit >= 2, "Objekt für diesen Inhalt vergrößern.");
    surface.white(frame);
    let left = (frame.width() - n * unit) / 2;
    let top = (frame.height() - n * unit) / 2;
    for y in 0..n {
        for x in 0..n {
            if code[(x as usize, y as usize)] == qrcode::Color::Dark {
                surface.paint(
                    frame.at(left + x * unit, top + y * unit, unit, unit),
                    |_| 255,
                );
            }
        }
    }
    Ok(())
}
