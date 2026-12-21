use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub const DPI: f32 = 360.;
pub const DOTS_PER_MM: f32 = DPI / 25.4;
pub const MIN_LENGTH: f32 = 27.;
pub const MAX_LENGTH: f32 = 1000.;
pub const FEED_DOTS: u32 = 14;
pub const MAX_IMAGE_BYTES: usize = 6 * 1024 * 1024;
pub const MAX_EMBEDDED_BYTES: usize = 20 * 1024 * 1024;
pub const MAX_OBJECTS: usize = 100;
pub const MIN_POINTS: f32 = 2.;
pub const MAX_POINTS: f32 = 144.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tape {
    Mm35,
    Mm6,
    Mm9,
    Mm12,
    Mm18,
    #[default]
    Mm24,
    Mm36,
}

impl Tape {
    pub const ALL: [Self; 7] = [
        Self::Mm35,
        Self::Mm6,
        Self::Mm9,
        Self::Mm12,
        Self::Mm18,
        Self::Mm24,
        Self::Mm36,
    ];

    pub fn code(self) -> u8 {
        match self {
            Self::Mm35 => 4,
            Self::Mm6 => 6,
            Self::Mm9 => 9,
            Self::Mm12 => 12,
            Self::Mm18 => 18,
            Self::Mm24 => 24,
            Self::Mm36 => 36,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|tape| tape.code() == code)
    }

    pub fn mm(self) -> f32 {
        if self == Self::Mm35 {
            3.5
        } else {
            f32::from(self.code())
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mm35 => "3,5 mm",
            Self::Mm6 => "6 mm",
            Self::Mm9 => "9 mm",
            Self::Mm12 => "12 mm",
            Self::Mm18 => "18 mm",
            Self::Mm24 => "24 mm",
            Self::Mm36 => "36 mm",
        }
    }

    /// Left, printable, right, in physical head pins from the first byte (manual §2.3.5).
    pub fn pins(self) -> (u32, u32, u32) {
        match self {
            Self::Mm35 => (248, 48, 264),
            Self::Mm6 => (240, 64, 256),
            Self::Mm9 => (219, 106, 235),
            Self::Mm12 => (197, 150, 213),
            Self::Mm18 => (155, 234, 171),
            Self::Mm24 => (112, 320, 128),
            Self::Mm36 => (45, 454, 61),
        }
    }

    pub fn width_dots(self) -> u32 {
        // Device table §2.3.2 uses discrete widths, including 48 dots for 3.5 mm.
        match self {
            Self::Mm35 => 48,
            Self::Mm6 => 84,
            Self::Mm9 => 128,
            Self::Mm12 => 170,
            Self::Mm18 => 256,
            Self::Mm24 => 340,
            Self::Mm36 => 512,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Alignment {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center(self) -> (f32, f32) {
        (self.x + self.w / 2., self.y + self.h / 2.)
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }
}

/// Clockwise rotation in editor coordinates, where y increases downwards.
#[derive(Clone, Copy, Debug)]
pub struct Rotation {
    center: (f32, f32),
    sin: f32,
    cos: f32,
}

impl Rotation {
    pub fn new(center: (f32, f32), degrees: f32) -> Self {
        // Exact quarter turns keep raster boundaries and automatic lengths stable.
        let (sin, cos) = match degrees.rem_euclid(360.) {
            0. => (0., 1.),
            90. => (1., 0.),
            180. => (0., -1.),
            270. => (-1., 0.),
            angle => angle.to_radians().sin_cos(),
        };
        Self { center, sin, cos }
    }

    pub fn inverse(self) -> Self {
        Self {
            sin: -self.sin,
            ..self
        }
    }

    pub fn vector(self, x: f32, y: f32) -> (f32, f32) {
        (x * self.cos - y * self.sin, x * self.sin + y * self.cos)
    }

    pub fn point(self, x: f32, y: f32) -> (f32, f32) {
        let (cx, cy) = self.center;
        let (dx, dy) = self.vector(x - cx, y - cy);
        (cx + dx, cy + dy)
    }

    pub fn corners(self, rect: Rect) -> [(f32, f32); 4] {
        [
            self.point(rect.x, rect.y),
            self.point(rect.right(), rect.y),
            self.point(rect.right(), rect.bottom()),
            self.point(rect.x, rect.bottom()),
        ]
    }

    pub fn bounds(self, rect: Rect) -> Rect {
        let (cx, cy) = rect.center();
        let (cx, cy) = self.point(cx, cy);
        let w = self.cos.abs() * rect.w + self.sin.abs() * rect.h;
        let h = self.sin.abs() * rect.w + self.cos.abs() * rect.h;
        Rect {
            x: cx - w / 2.,
            y: cy - h / 2.,
            w,
            h,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Rectangle,
    Ellipse,
    Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Symbol {
    Arrow,
    Warning,
    Check,
    Star,
}

impl Symbol {
    pub fn name(self) -> &'static str {
        match self {
            Self::Arrow => "Pfeil",
            Self::Warning => "Warnung",
            Self::Check => "Häkchen",
            Self::Star => "Stern",
        }
    }
}

/// Older files used the object rectangle as a wrapping and clipping area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum TextLayout {
    #[default]
    Frame,
    Natural,
    /// Retain the line breaks of a previously wrapped label as the font scales.
    Wrapped {
        width_em: f32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Content {
    Text {
        value: String,
        family: String,
        points: f32,
        bold: bool,
        #[serde(default)]
        italic: bool,
        align: Alignment,
        #[serde(default)]
        layout: TextLayout,
    },
    Image {
        name: String,
        png: std::sync::Arc<str>,
    },
    Shape {
        shape: Shape,
        stroke_mm: f32,
        filled: bool,
    },
    Symbol(Symbol),
    Barcode(String),
    Qr(String),
}

impl Content {
    pub fn title(&self) -> &'static str {
        match self {
            Self::Text { .. } => "Text",
            Self::Image { .. } => "Bild",
            Self::Shape { shape, .. } => match shape {
                Shape::Rectangle => "Rechteck",
                Shape::Ellipse => "Ellipse",
                Shape::Line => "Linie",
            },
            Self::Symbol(symbol) => symbol.name(),
            Self::Barcode(_) => "Code 128",
            Self::Qr(_) => "QR-Code",
        }
    }

    pub fn name(&self) -> String {
        match self {
            Self::Text { value, .. } => {
                let name: String = value
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(32)
                    .collect();
                if name.trim().is_empty() {
                    self.title().into()
                } else {
                    name
                }
            }
            Self::Image { name, .. } => name.clone(),
            other => other.title().into(),
        }
    }

    pub fn text(value: impl Into<String>, points: f32) -> Self {
        Self::Text {
            value: value.into(),
            family: "Noto Sans".into(),
            points,
            bold: false,
            italic: false,
            align: Alignment::Left,
            layout: TextLayout::Frame,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: u64,
    pub bounds: Rect,
    /// Clockwise degrees about the center of the unrotated bounds.
    #[serde(default)]
    pub rotation: f32,
    pub content: Content,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub locked: bool,
}

impl Object {
    pub fn transform(&self) -> Rotation {
        Rotation::new(self.bounds.center(), self.rotation)
    }

    pub fn rotated_bounds(&self) -> Rect {
        if self.rotation == 0. {
            self.bounds
        } else {
            self.transform().bounds(self.bounds)
        }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.hit_test(x, y, 0.)
    }

    pub fn hit_test(&self, x: f32, y: f32, tolerance: f32) -> bool {
        let (x, y) = self.transform().inverse().point(x, y);
        let b = self.bounds;
        if let Content::Shape {
            shape: Shape::Rectangle,
            stroke_mm,
            ..
        } = self.content
        {
            let edge = (x - b.x)
                .min(b.right() - x)
                .min(y - b.y)
                .min(b.bottom() - y);
            return edge >= -tolerance && edge <= stroke_mm + tolerance;
        }
        b.contains(x, y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Guide {
    Vertical(f32),
    Horizontal(f32),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    pub tape: Tape,
    pub manual_length: Option<f32>,
    pub orientation: Orientation,
    pub margin_along: f32,
    pub margin_across: f32,
    pub objects: Vec<Object>,
    #[serde(default)]
    pub guides: Vec<Guide>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            version: 1,
            tape: Tape::default(),
            manual_length: Some(64.),
            orientation: Orientation::Landscape,
            margin_along: 2.,
            margin_across: 0.,
            objects: Vec::new(),
            guides: Vec::new(),
        }
    }
}

impl Document {
    pub fn object_at(&self, x: f32, y: f32, tolerance: f32) -> Option<&Object> {
        self.objects
            .iter()
            .rev()
            .find(|o| !o.hidden && o.hit_test(x, y, tolerance))
    }

    pub fn length(&self) -> f32 {
        self.manual_length.unwrap_or_else(|| {
            let end = self
                .objects
                .iter()
                .filter(|o| !o.hidden)
                .map(|object| match self.orientation {
                    Orientation::Landscape => object.rotated_bounds().right(),
                    Orientation::Portrait => object.rotated_bounds().bottom(),
                })
                .fold(0., f32::max);
            (end + self.margin_along).ceil().max(MIN_LENGTH)
        })
    }

    pub fn size_mm(&self) -> (f32, f32) {
        let tape_width = self.tape.width_dots() as f32 / DOTS_PER_MM;
        match self.orientation {
            Orientation::Landscape => (self.length(), tape_width),
            Orientation::Portrait => (tape_width, self.length()),
        }
    }

    pub fn physical_size_dots(&self) -> (u32, u32) {
        (
            (self.length() * DOTS_PER_MM).round() as u32,
            self.tape.width_dots(),
        )
    }

    pub fn across_inset_dots(&self) -> u32 {
        (self.tape.width_dots() - self.tape.pins().1) / 2
    }

    pub fn printable(&self) -> Rect {
        let inset = self.across_inset_dots() as f32 / DOTS_PER_MM + self.margin_across;
        let width = self.tape.pins().1 as f32 / DOTS_PER_MM - 2. * self.margin_across;
        let along = self.margin_along.max(FEED_DOTS as f32 / DOTS_PER_MM);
        let length = self.length() - 2. * along;
        match self.orientation {
            Orientation::Landscape => Rect {
                x: along,
                y: inset,
                w: length,
                h: width,
            },
            // Rotation maps the physical tape margins onto the editor’s vertical feed axis.
            Orientation::Portrait => Rect {
                x: self.tape.width_dots() as f32 / DOTS_PER_MM - (inset + width),
                y: along,
                w: width,
                h: length,
            },
        }
    }

    pub fn insert(&mut self, bounds: Rect, content: Content) -> u64 {
        let id = (1..)
            .find(|id| self.objects.iter().all(|object| object.id != *id))
            .unwrap();
        self.objects.push(Object {
            id,
            bounds,
            rotation: 0.,
            content,
            hidden: false,
            locked: false,
        });
        id
    }

    /// Move an object to the layer currently occupied by the target.
    pub fn move_layer(&mut self, moved: u64, target: u64) {
        if let (Some(from), Some(to)) = (
            self.objects.iter().position(|object| object.id == moved),
            self.objects.iter().position(|object| object.id == target),
        ) && from != to
        {
            let object = self.objects.remove(from);
            self.objects.insert(to, object);
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.version == 1,
            "Dieses Dokumentformat wird nicht unterstützt."
        );
        ensure!(
            (MIN_LENGTH..=MAX_LENGTH).contains(&self.length()),
            "Die Etikettenlänge muss zwischen {MIN_LENGTH} und {MAX_LENGTH} mm liegen."
        );
        ensure!(
            (1. ..=127.).contains(&self.margin_along),
            "Der Längsrand muss 1 bis 127 mm betragen."
        );
        ensure!(
            (0. ..=18.).contains(&self.margin_across),
            "Ungültiger Querrand."
        );
        let printable = self.printable();
        ensure!(
            printable.w >= 0.3 && printable.h >= 0.3,
            "Die Ränder lassen keinen Druckbereich übrig."
        );
        ensure!(
            self.objects.len() <= MAX_OBJECTS && self.guides.len() <= 100,
            "Zu viele Objekte oder Hilfslinien."
        );
        let mut ids = std::collections::HashSet::new();
        let mut embedded = 0;
        for object in &self.objects {
            ensure!(
                object.id > 0 && ids.insert(object.id),
                "Doppelte oder ungültige Objekt-ID."
            );
            let Rect { x, y, w, h } = object.bounds;
            ensure!(object.rotation.is_finite(), "Ungültiger Drehwinkel.");
            ensure!(
                [x, y].into_iter().all(|v| (-1000. ..=1000.).contains(&v))
                    && [w, h].into_iter().all(|v| (0.2..=1000.).contains(&v)),
                "Ungültige Objektmaße."
            );
            match &object.content {
                Content::Text {
                    value,
                    family,
                    points,
                    layout,
                    ..
                } => ensure!(
                    value.len() <= 8192
                        && family.len() <= 180
                        && (MIN_POINTS..=MAX_POINTS).contains(points)
                        && !matches!(layout, TextLayout::Wrapped { width_em } if !(0.001..=1500.).contains(width_em)),
                    "Ungültiger Text oder Schriftgrad."
                ),
                Content::Image { name, png } => {
                    ensure!(
                        name.len() <= 1024 && png.len() <= MAX_IMAGE_BYTES * 4 / 3 + 4,
                        "Das Bild ist zu groß."
                    );
                    embedded += png.len();
                    ensure!(
                        embedded <= MAX_EMBEDDED_BYTES,
                        "Zu viele Bilddaten im Dokument."
                    );
                }
                Content::Shape { stroke_mm, .. } => {
                    ensure!((0.1..=10.).contains(stroke_mm), "Ungültige Linienstärke.")
                }
                Content::Barcode(value) => ensure!(
                    (1..=64).contains(&value.len())
                        && value.bytes().all(|b| (32..=126).contains(&b)),
                    "Code 128 unterstützt 1 bis 64 druckbare ASCII-Zeichen."
                ),
                Content::Qr(value) => ensure!(
                    (1..=1024).contains(&value.len()),
                    "QR-Inhalt muss 1 bis 1024 Bytes enthalten."
                ),
                Content::Symbol(_) => {}
            }
        }
        ensure!(
            self.guides.iter().all(|g| match g {
                Guide::Vertical(v) | Guide::Horizontal(v) => (0. ..=MAX_LENGTH).contains(v),
            }),
            "Ungültige Hilfslinie."
        );
        Ok(())
    }

    pub fn clipped(&self) -> Vec<&Object> {
        let area = self.printable();
        let tolerance = 0.025;
        self.objects
            .iter()
            .filter(|o| {
                let b = o.rotated_bounds();
                !o.hidden
                    && (b.x < area.x - tolerance
                        || b.y < area.y - tolerance
                        || b.right() > area.right() + tolerance
                        || b.bottom() > area.bottom() + tolerance)
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
pub enum Template {
    Ordner,
    Inventar,
    Kabel,
    Test,
}

impl Template {
    pub const ALL: [Self; 4] = [Self::Ordner, Self::Inventar, Self::Kabel, Self::Test];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ordner => "Ordner · 24 mm",
            Self::Inventar => "Inventar · 36 mm",
            Self::Kabel => "Kabel · 12 mm",
            Self::Test => "Testetikett · 24 mm",
        }
    }

    pub fn document(self) -> Document {
        let mut doc = Document::default();
        match self {
            Self::Ordner => {
                doc.insert(
                    Rect {
                        x: 4.,
                        y: 7.,
                        w: 56.,
                        h: 10.,
                    },
                    Content::text("Projektunterlagen", 15.),
                );
            }
            Self::Inventar => {
                doc.tape = Tape::Mm36;
                doc.insert(
                    Rect {
                        x: 4.,
                        y: 5.,
                        w: 38.,
                        h: 9.,
                    },
                    Content::text("Inventar 001", 15.),
                );
                doc.insert(
                    Rect {
                        x: 4.,
                        y: 16.,
                        w: 35.,
                        h: 12.,
                    },
                    Content::Barcode("INV-001".into()),
                );
                doc.insert(
                    Rect {
                        x: 42.,
                        y: 6.,
                        w: 18.,
                        h: 18.,
                    },
                    Content::Qr("INV-001".into()),
                );
            }
            Self::Kabel => {
                doc.tape = Tape::Mm12;
                doc.manual_length = Some(42.);
                doc.insert(
                    Rect {
                        x: 3.,
                        y: 2.,
                        w: 36.,
                        h: 7.,
                    },
                    Content::text("NETZ 01 →", 11.),
                );
            }
            Self::Test => {
                doc.insert(
                    Rect {
                        x: 3.,
                        y: 4.,
                        w: 38.,
                        h: 6.,
                    },
                    Content::text("PT-P900W →", 12.),
                );
                doc.insert(
                    Rect {
                        x: 3.,
                        y: 12.,
                        w: 38.,
                        h: 7.,
                    },
                    Content::Barcode("PT900".into()),
                );
                doc.insert(
                    Rect {
                        x: 44.,
                        y: 4.,
                        w: 15.,
                        h: 15.,
                    },
                    Content::Qr("PT-P900W".into()),
                );
            }
        }
        doc
    }
}
