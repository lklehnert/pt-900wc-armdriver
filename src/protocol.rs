use image::GrayImage;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::document::{FEED_DOTS, Tape};

pub const PORT: u16 = 9100;
pub const QUERY: [u8; 3] = [0x1b, b'i', b'S'];
pub const STATUS_LEN: usize = 32;
const PT_P900W_MODEL: u8 = 0x6f;
pub const LINE_BYTES: usize = 70;
pub const MAX_COPIES: u8 = 99;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cut {
    #[default]
    Full,
    Half,
    None,
}

impl Cut {
    pub const ALL: [Self; 3] = [Self::Full, Self::Half, Self::None];
    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "Vollschnitt je Kopie",
            Self::Half => "Halbschnitt · Vollschnitt am Ende",
            Self::None => "Vorschub ohne Schnitt",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Reply,
    Complete,
    Error,
    PowerOff,
    Notification,
    Phase,
    Other(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub kind: StatusKind,
    pub phase: u8,
    pub phase_number: u16,
    pub media_type: u8,
    pub width: u8,
    pub tape_color: u8,
    pub ink_color: u8,
    pub error_1: u8,
    pub error_2: u8,
    pub extended_error: u8,
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("Ungültige Statusantwort. Prüfen Sie IP-Adresse und RAW-Port 9100.")]
    InvalidStatus,
    #[error("Das Gerät ist kein PT-P900W (Modellkennung 0x{0:02X}).")]
    WrongModel(u8),
    #[error("Drucker meldet: {0}")]
    Device(String),
    #[error("Der Drucker ist beschäftigt. Versuchen Sie es nach dem laufenden Auftrag erneut.")]
    Busy,
    #[error("Bandbreite stimmt nicht überein. Dokument: {expected}. Drucker: {actual}.")]
    WrongWidth {
        expected: &'static str,
        actual: String,
    },
    #[error(
        "Der Drucker meldet ein ungeeignetes Druckmedium (Typ 0x{0:02X}). Verwenden Sie TZe-Band."
    )]
    WrongMedia(u8),
    #[error("Das Druckraster entspricht nicht den Geräteabmessungen.")]
    Geometry,
    #[error("Die Kopienanzahl muss zwischen 1 und 99 liegen.")]
    Copies,
}

impl Status {
    pub fn parse(b: &[u8; STATUS_LEN]) -> Result<Self, ProtocolError> {
        if b[..4] != [0x80, 0x20, b'B', b'0'] {
            return Err(ProtocolError::InvalidStatus);
        }
        // Brother's matching model section in bsp15bl.ini has ModelCode = 0x6F.
        if b[4] != PT_P900W_MODEL {
            return Err(ProtocolError::WrongModel(b[4]));
        }
        let kind = match b[18] {
            0 => StatusKind::Reply,
            1 => StatusKind::Complete,
            2 => StatusKind::Error,
            4 => StatusKind::PowerOff,
            5 => StatusKind::Notification,
            6 => StatusKind::Phase,
            other => StatusKind::Other(other),
        };
        Ok(Self {
            kind,
            phase: b[19],
            phase_number: u16::from_be_bytes([b[20], b[21]]),
            media_type: b[11],
            width: b[10],
            tape_color: b[24],
            ink_color: b[25],
            error_1: b[8],
            error_2: b[9],
            extended_error: b[7],
        })
    }

    pub fn ready(self) -> bool {
        self.phase == 0 && self.phase_number == 0
    }

    /// Width suitable for an editable Bandwerk label. Specialty media may reuse TZe width codes.
    pub fn detected_tape(self) -> Option<Tape> {
        if self.kind != StatusKind::Reply || !self.tze_media() || self.check_errors().is_err() {
            return None;
        }
        Tape::from_code(self.width)
    }

    fn tze_media(self) -> bool {
        matches!(self.media_type, 0x01 | 0x03 | 0x04 | 0x14 | 0x15)
            && self.tape_color < 0xf0
            && self.ink_color < 0xf0
    }

    pub fn band(self) -> String {
        if self.width == 0 {
            return "Kein Band".into();
        }
        let width = Tape::from_code(self.width)
            .map_or_else(|| format!("{} mm", self.width), |tape| tape.label().into());
        let kind = match self.media_type {
            1 => "laminiert",
            3 => "unlaminiert",
            4 => "Textil",
            0x14 => "Flex-ID",
            0x15 => "Satin",
            0x11 | 0x17 => "Schrumpfschlauch",
            0x13 => "FLe",
            _ => "unbekannter Typ",
        };
        format!("{width} · {kind}")
    }

    pub fn check_errors(self) -> Result<(), ProtocolError> {
        let first = [
            (0x01, "Kein Band eingelegt"),
            (0x02, "Band verbraucht"),
            (0x04, "Schneideeinheit blockiert"),
            (0x08, "Akku schwach"),
            (0x40, "Netzteilspannung zu hoch"),
        ];
        let second = [
            (0x01, "Falsches Band"),
            (0x02, "Rasterpuffer voll"),
            (0x04, "Kommunikationsfehler"),
            (0x08, "Empfangspuffer voll"),
            (0x10, "Gehäusedeckel offen"),
            (0x20, "Druckkopf überhitzt"),
            (0x40, "Bandmarkierung fehlt"),
            (0x80, "Systemfehler"),
        ];
        let mut errors = Vec::new();
        for (byte, masks) in [(self.error_1, &first[..]), (self.error_2, &second[..])] {
            for (mask, description) in masks {
                if byte & mask != 0 {
                    errors.push(*description);
                }
            }
        }
        match self.extended_error {
            0 => {}
            0x10 => errors.push("Ende des FLe-Bands"),
            0x1d => errors.push("Auflösung für dieses Band nicht unterstützt"),
            0x1e => errors.push("Netzteilverbindung unterbrochen"),
            0x21 => errors.push("Band nicht kompatibel"),
            _ => errors.push("Unbekannter erweiterter Fehler"),
        }
        if self.kind == StatusKind::PowerOff {
            errors.push("Gerät ausgeschaltet");
        }
        if self.kind == StatusKind::Error
            || self.error_1 != 0
            || self.error_2 != 0
            || !errors.is_empty()
        {
            if errors.is_empty() {
                errors.push("Unbekannter Gerätefehler");
            }
            return Err(ProtocolError::Device(format!(
                "{} (E1={:02X}, E2={:02X}, EX={:02X})",
                errors.join(", "),
                self.error_1,
                self.error_2,
                self.extended_error
            )));
        }
        Ok(())
    }

    pub fn preflight(self, tape: Tape, cut: Cut) -> Result<(), ProtocolError> {
        self.check_errors()?;
        if !self.ready() {
            return Err(ProtocolError::Busy);
        }
        if self.width != tape.code() {
            return Err(ProtocolError::WrongWidth {
                expected: tape.label(),
                actual: self.band(),
            });
        }
        // Fabric/satin and non-laminated specialty stock require manual handling.
        if !self.tze_media() || (cut != Cut::None && matches!(self.media_type, 0x03 | 0x04 | 0x15))
        {
            return Err(ProtocolError::WrongMedia(self.media_type));
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct RasterPage {
    tape: Tape,
    rows: Vec<[u8; LINE_BYTES]>,
}

impl RasterPage {
    /// Each x column is a feed line. Map the nominal tape image to its physical head pins.
    pub fn from_physical(tape: Tape, paper: &GrayImage) -> Result<Self, ProtocolError> {
        let (left, printable, _) = tape.pins();
        if paper.height() != tape.width_dots() || !(382..=14173).contains(&paper.width()) {
            return Err(ProtocolError::Geometry);
        }
        let inset = (paper.height() - printable) / 2;
        let mut rows = Vec::with_capacity((paper.width() - 2 * FEED_DOTS) as usize);
        for x in FEED_DOTS..paper.width() - FEED_DOTS {
            let mut line = [0; LINE_BYTES];
            for y in 0..printable {
                if paper.get_pixel(x, y + inset).0[0] == 0 {
                    let pin = (y + left) as usize;
                    line[pin / 8] |= 0x80 >> (pin % 8);
                }
            }
            rows.push(line);
        }
        Ok(Self { tape, rows })
    }

    pub fn tape(&self) -> Tape {
        self.tape
    }

    pub fn encode(&self, first: bool, last: bool, cut: Cut, media_type: u8) -> Vec<u8> {
        self.encode_with_status(first, last, cut, media_type, true)
    }

    pub(crate) fn encode_with_status(
        &self,
        first: bool,
        last: bool,
        cut: Cut,
        media_type: u8,
        notify: bool,
    ) -> Vec<u8> {
        let mut data = Vec::with_capacity(240 + self.rows.len() * (LINE_BYTES + 3));
        if first {
            data.resize(200, 0);
            data.extend([0x1b, b'@']);
        }
        data.extend([0x1b, b'i', b'a', 0x01]); // raster command mode
        // Brother §4: validate width, encode the raster count and opt into RAW notifications.
        data.extend([
            0x1b,
            b'i',
            b'z',
            if notify { 0x84 } else { 0x04 },
            0,
            self.tape.code(),
            0,
        ]);
        data.extend((self.rows.len() as u32).to_le_bytes());
        data.extend([
            if last {
                2
            } else if first {
                0
            } else {
                1
            },
            0,
        ]);
        let full_cut = cut == Cut::Full || (cut == Cut::Half && last);
        data.extend([0x1b, b'i', b'M', if full_cut { 0x40 } else { 0 }]);
        data.extend([0x1b, b'i', b'A', u8::from(full_cut)]);
        let mut advanced = if last { 0x08 } else { 0 };
        if cut == Cut::Half {
            advanced |= 0x04;
        }
        if !matches!(media_type, 0x01 | 0x14) {
            advanced |= 0x10;
        }
        data.extend([0x1b, b'i', b'K', advanced]);
        data.extend([0x1b, b'i', b'd', FEED_DOTS as u8, 0]);
        data.extend([b'M', 0]); // Uncompressed, fixed 70 bytes per line.
        for line in &self.rows {
            data.extend([b'G', LINE_BYTES as u8, 0]);
            data.extend_from_slice(line);
        }
        data.push(if last { 0x1a } else { 0x0c });
        data
    }
}
