use std::time::Duration;

use bandwerk::{
    document::{Content, Document, Orientation, Rect, Tape, Template},
    network::{self, NetworkError, Timeouts},
    protocol::{Cut, LINE_BYTES, ProtocolError, QUERY, RasterPage, Status, StatusKind},
    raster::Rasterizer,
    storage,
};
use image::{GrayImage, Luma};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

fn paper(tape: Tape) -> GrayImage {
    let mut image = GrayImage::from_pixel(383, tape.width_dots(), Luma([255]));
    let inset = (tape.width_dots() - tape.pins().1) / 2;
    image.put_pixel(14, inset, Luma([0]));
    image.put_pixel(14, inset + tape.pins().1 - 1, Luma([0]));
    image.put_pixel(368, inset + 1, Luma([0]));
    image
}

fn status_frame(width: u8, kind: u8, phase: u8) -> [u8; 32] {
    let mut frame = [0; 32];
    frame[..5].copy_from_slice(&[0x80, 0x20, b'B', b'0', 0x6f]);
    frame[5] = b'0';
    frame[10] = width;
    frame[11] = 1;
    frame[18] = kind;
    frame[19] = phase;
    frame
}

#[test]
fn head_pins_and_endianness_match_tze_table() {
    for tape in Tape::ALL {
        let (left, print, right) = tape.pins();
        assert_eq!(left + print + right, 560);
        let page = RasterPage::from_physical(tape, &paper(tape)).unwrap();
        let data = page.encode(true, true, Cut::Full, 1);
        assert!(data[..200].iter().all(|byte| *byte == 0));
        assert_eq!(
            &data[200..219],
            &[
                0x1b,
                b'@',
                0x1b,
                b'i',
                b'a',
                1,
                0x1b,
                b'i',
                b'z',
                0x84,
                0,
                tape.code(),
                0,
                0x63,
                1,
                0,
                0,
                2,
                0,
            ]
        );
        assert_eq!(
            &data[219..241],
            &[
                0x1b, b'i', b'M', 0x40, 0x1b, b'i', b'A', 1, 0x1b, b'i', b'K', 8, 0x1b, b'i', b'd',
                14, 0, b'M', 0, b'G', 70, 0,
            ]
        );
        let mut expected = [0_u8; LINE_BYTES];
        for pin in [left, left + print - 1] {
            expected[(pin / 8) as usize] |= 0x80 >> (pin % 8);
        }
        assert_eq!(&data[241..241 + LINE_BYTES], &expected);
        assert_eq!(data.len(), 238 + 355 * 73 + 1);
        assert_eq!(data.last(), Some(&0x1a));
    }
}

#[test]
fn status_model_media_and_errors_are_validated() {
    let mut frame = status_frame(24, 0, 0);
    let status = Status::parse(&frame).unwrap();
    assert_eq!(status.kind, StatusKind::Reply);
    assert_eq!(status.band(), "24 mm · laminiert");
    assert!(matches!(
        status.preflight(Tape::Mm12, Cut::Full),
        Err(ProtocolError::WrongWidth { .. })
    ));
    frame[9] = 0x10;
    assert!(
        Status::parse(&frame)
            .unwrap()
            .check_errors()
            .unwrap_err()
            .to_string()
            .contains("deckel")
    );
    frame[9] = 0;
    frame[11] = 4;
    assert!(
        Status::parse(&frame)
            .unwrap()
            .preflight(Tape::Mm24, Cut::None)
            .is_ok()
    );
    assert!(
        Status::parse(&frame)
            .unwrap()
            .preflight(Tape::Mm24, Cut::Full)
            .is_err()
    );
    frame[4] = 0x69;
    assert!(matches!(
        Status::parse(&frame),
        Err(ProtocolError::WrongModel(0x69))
    ));
    frame[4] = 0x70;
    assert!(matches!(
        Status::parse(&frame),
        Err(ProtocolError::WrongModel(0x70))
    ));
}

#[test]
fn tape_detection_uses_media_type_and_rejects_invalid_status() {
    for tape in Tape::ALL {
        let frame = status_frame(tape.code(), 0, 0);
        assert_eq!(Status::parse(&frame).unwrap().detected_tape(), Some(tape));
    }

    let mut frame = status_frame(12, 0, 0);
    for media in [0x00, 0x11, 0x13, 0x17, 0xff] {
        frame[11] = media;
        assert_eq!(Status::parse(&frame).unwrap().detected_tape(), None);
    }
    frame[11] = 1;
    frame[9] = 0x10;
    assert_eq!(Status::parse(&frame).unwrap().detected_tape(), None);
    assert_eq!(
        Status::parse(&status_frame(0, 0, 0))
            .unwrap()
            .detected_tape(),
        None
    );
    assert_eq!(
        Status::parse(&status_frame(12, 5, 0))
            .unwrap()
            .detected_tape(),
        None
    );
}

#[test]
fn layer_drop_moves_to_the_target_position_in_both_directions() {
    let mut doc = Template::Inventar.document();
    let original = doc.objects.clone();
    let [bottom, middle, top] = original.as_slice() else {
        panic!("Die Inventarvorlage muss drei Ebenen enthalten");
    };
    doc.move_layer(bottom.id, top.id);
    assert_eq!(doc.objects, [middle.clone(), top.clone(), bottom.clone()]);
    doc.move_layer(bottom.id, middle.id);
    assert_eq!(doc.objects, original);
    doc.move_layer(bottom.id, u64::MAX);
    assert_eq!(doc.objects, original);
}

#[test]
fn templates_rasterize_without_code_errors_and_png_has_density() {
    let mut rasterizer = Rasterizer::default();
    for template in Template::ALL {
        let doc = template.document();
        assert!(doc.clipped().is_empty(), "{}", template.name());
        let label = rasterizer.render(&doc).unwrap();
        assert!(
            label.code_errors.is_empty(),
            "{} {:?}",
            template.name(),
            label.code_errors
        );
        assert!(label.paper.pixels().any(|pixel| pixel[0] == 0));
        assert!(
            label
                .paper
                .pixels()
                .all(|pixel| pixel[0] == 0 || pixel[0] == 255)
        );
        assert_eq!(label.paper.dimensions(), doc.physical_size_dots());
        let png = label.png().unwrap();
        assert!(png.windows(4).any(|bytes| bytes == b"pHYs"));
        assert_eq!(
            image::load_from_memory(&png).unwrap().to_luma8(),
            label.paper
        );
    }
}

#[test]
fn auto_length_and_portrait_use_feed_axis_with_correct_rotation() {
    let mut doc = Document {
        orientation: Orientation::Portrait,
        manual_length: None,
        ..Default::default()
    };
    doc.insert(
        Rect {
            x: 5.,
            y: 30.,
            w: 8.,
            h: 12.,
        },
        Content::Symbol(document_symbol()),
    );
    assert_eq!(doc.length(), 44.);
    let label = Rasterizer::default().render(&doc).unwrap();
    let (length, width) = doc.physical_size_dots();
    assert_eq!(label.paper.dimensions(), (width, length));
    let physical = label.physical(doc.orientation);
    assert_eq!(physical.dimensions(), (length, width));
    for (x, y, pixel) in label.paper.enumerate_pixels() {
        assert_eq!(pixel, physical.get_pixel(y, width - x - 1));
    }
    assert!(RasterPage::from_physical(doc.tape, &physical).is_ok());
}

fn document_symbol() -> bandwerk::document::Symbol {
    bandwerk::document::Symbol::Arrow
}

#[test]
fn rotation_round_trips_and_defaults_to_zero_for_older_documents() {
    let mut doc: Document =
        serde_json::from_str(include_str!("../docs/test-36mm.bandwerk")).unwrap();
    assert!(doc.objects.iter().all(|o| o.rotation == 0.));
    doc.objects[0].rotation = 27.5;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("winkel.bandwerk");
    storage::save_document(&path, &doc).unwrap();
    assert_eq!(storage::open_document(&path).unwrap(), doc);
    doc.objects[0].rotation = f32::NAN;
    assert!(doc.validate().is_err());
}

#[test]
fn rotated_extents_drive_hit_testing_clipping_and_auto_length() {
    let mut doc = Document {
        tape: Tape::Mm36,
        manual_length: None,
        ..Default::default()
    };
    doc.insert(
        Rect {
            x: 30.,
            y: 12.,
            w: 20.,
            h: 4.,
        },
        Content::Symbol(document_symbol()),
    );
    assert_eq!(doc.length(), 52.);
    doc.objects[0].rotation = 90.;
    let o = &doc.objects[0];
    assert_eq!(
        o.rotated_bounds(),
        Rect {
            x: 38.,
            y: 4.,
            w: 4.,
            h: 20.
        }
    );
    assert_eq!(doc.length(), 44.);
    assert!(o.contains(40., 5.));
    assert!(!o.contains(31., 14.));
    assert!(doc.clipped().is_empty());
    doc.objects[0].rotation = 45.;
    assert!(!doc.objects[0].contains(32., 22.));
    assert!(doc.objects[0].contains(45., 19.));
    doc.orientation = Orientation::Portrait;
    doc.objects[0].bounds.x = 8.;
    doc.objects[0].bounds.y = 31.;
    doc.objects[0].rotation = 90.;
    assert_eq!(doc.length(), 45.);
    doc.objects[0].bounds.x = -9.;
    assert_eq!(doc.clipped().len(), 1);
}

#[test]
fn quarter_turn_matches_pixel_rotation_for_every_content_type() {
    use bandwerk::document::{DOTS_PER_MM, Shape};
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let mut renderer = Rasterizer::default();
    let sample = renderer
        .render(&Template::Test.document())
        .unwrap()
        .png()
        .unwrap();
    let content = [
        Content::text("Test", 10.),
        Content::Image {
            name: "test.png".into(),
            png: STANDARD.encode(sample).into(),
        },
        Content::Shape {
            shape: Shape::Line,
            stroke_mm: 0.4,
            filled: false,
        },
        Content::Symbol(document_symbol()),
        Content::Barcode("PT900".into()),
        Content::Qr("TEST".into()),
    ];
    for kind in content {
        let mut doc = Document {
            tape: Tape::Mm36,
            ..Default::default()
        };
        let mm = |dots: u32| dots as f32 / DOTS_PER_MM;
        doc.insert(
            Rect {
                x: mm(160),
                y: mm(170),
                w: mm(320),
                h: mm(160),
            },
            kind,
        );
        let original = renderer.render(&doc).unwrap();
        assert!(original.code_errors.is_empty());
        let crop = image::imageops::crop_imm(&original.paper, 160, 170, 320, 160).to_image();
        assert!(crop.pixels().any(|p| p[0] == 0));
        doc.objects[0].rotation = 90.;
        let rotated = renderer.render(&doc).unwrap();
        assert!(rotated.code_errors.is_empty());
        let mut expected =
            GrayImage::from_pixel(original.paper.width(), original.paper.height(), Luma([255]));
        image::imageops::replace(&mut expected, &image::imageops::rotate90(&crop), 240, 90);
        assert!(
            rotated.paper == expected,
            "{}",
            doc.objects[0].content.title()
        );
        let page = RasterPage::from_physical(doc.tape, &rotated.physical(doc.orientation)).unwrap();
        assert_ne!(
            page.encode(true, true, Cut::Full, 1),
            RasterPage::from_physical(doc.tape, &original.paper)
                .unwrap()
                .encode(true, true, Cut::Full, 1)
        );
    }
}

#[test]
fn diagonal_code_preserves_underlying_layers_outside_its_rotated_quiet_zone() {
    use bandwerk::document::{DOTS_PER_MM, Shape};
    let mut doc = Document::default();
    doc.insert(
        doc.printable(),
        Content::Shape {
            shape: Shape::Ellipse,
            stroke_mm: 0.3,
            filled: true,
        },
    );
    doc.insert(
        Rect {
            x: 12.,
            y: 6.,
            w: 12.,
            h: 12.,
        },
        Content::Qr("TEST".into()),
    );
    doc.objects[1].rotation = 45.;
    let mut renderer = Rasterizer::default();
    let result = renderer.render(&doc).unwrap();
    let at = |x: f32, y: f32| {
        result
            .paper
            .get_pixel((x * DOTS_PER_MM) as u32, (y * DOTS_PER_MM) as u32)[0]
    };
    assert!(result.code_errors.is_empty());
    assert_eq!(at(12.5, 6.5), 0);
    assert_eq!(at(18., 4.), 255);
    doc.objects[1].bounds.y = 2.;
    assert_eq!(doc.clipped().len(), 1);
    assert_eq!(renderer.render(&doc).unwrap().code_errors.len(), 1);
}

#[test]
fn rectangle_edges_select_the_frame_and_the_middle_selects_underlying_text() {
    use bandwerk::document::Shape;
    let mut doc = Document::default();
    let b = Rect {
        x: 16.,
        y: 7.,
        w: 22.,
        h: 10.,
    };
    let text = doc.insert(b, Content::text("Inhalt", 11.));
    let border = doc.insert(
        b,
        Content::Shape {
            shape: Shape::Rectangle,
            stroke_mm: 0.4,
            filled: true,
        },
    );
    for angle in [0., 41., 90., 180.] {
        doc.objects[1].rotation = angle;
        let transform = doc.objects[1].transform();
        let hit = |x, y| {
            let (x, y) = transform.point(x, y);
            doc.object_at(x, y, 0.1).map(|o| o.id)
        };
        assert_eq!(hit(27., 12.), Some(text));
        assert_eq!(hit(16.2, 12.), Some(border));
        assert_eq!(hit(27., 16.8), Some(border));
    }
    doc.objects[0].hidden = true;
    assert!(doc.object_at(27., 12., 0.1).is_none());
    let label = Rasterizer::default().render(&doc).unwrap();
    assert_eq!(label.paper.get_pixel(383, 170)[0], 255);
    assert!(label.paper.pixels().any(|p| p[0] == 0));
}

#[test]
fn fitting_legacy_text_keeps_ink_and_wrapped_lines_in_place() {
    use bandwerk::document::TextLayout;
    let mut renderer = Rasterizer::default();
    let mut wrapped = Document {
        tape: Tape::Mm36,
        ..Default::default()
    };
    wrapped.insert(
        Rect {
            x: 5.,
            y: 4.,
            w: 19.,
            h: 25.,
        },
        Content::text("Ein Text mit mehreren Worten", 10.),
    );
    for mut doc in [
        Template::Ordner.document(),
        serde_json::from_str(include_str!("../docs/test-36mm.bandwerk")).unwrap(),
        wrapped,
    ] {
        let before = renderer.render(&doc).unwrap().paper;
        for object in &mut doc.objects {
            renderer.fit_legacy_text(object);
            if let Content::Text { layout, .. } = object.content {
                assert_ne!(layout, TextLayout::Frame);
                assert_eq!(
                    renderer.text_size(&object.content).unwrap(),
                    (object.bounds.w, object.bounds.h)
                );
                let once = object.clone();
                renderer.fit_legacy_text(object);
                assert_eq!(*object, once);
            }
        }
        assert!(renderer.render(&doc).unwrap().paper == before);
    }
}

#[test]
fn natural_text_frame_tracks_italic_ink_and_explicit_newlines() {
    use bandwerk::document::{DOTS_PER_MM, TextLayout};
    let mut renderer = Rasterizer::default();
    let mut content = Content::text("Typ", 16.);
    if let Content::Text { italic, layout, .. } = &mut content {
        *italic = true;
        *layout = TextLayout::Natural;
    }
    let (single_w, single_h) = renderer.text_size(&content).unwrap();
    if let Content::Text { value, .. } = &mut content {
        value.push_str("\nHallo!");
    }
    let (w, h) = renderer.text_size(&content).unwrap();
    assert!(h > single_h * 1.8 && w > single_w);
    let mut doc = Document::default();
    doc.insert(Rect { x: 4., y: 4., w, h }, content);
    let label = renderer.render(&doc).unwrap();
    let mut ink = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, _) in label.paper.enumerate_pixels().filter(|(_, _, p)| p[0] == 0) {
        ink = (
            ink.0.min(x),
            ink.1.min(y),
            ink.2.max(x + 1),
            ink.3.max(y + 1),
        );
    }
    assert!(((ink.2 - ink.0) as f32 - w * DOTS_PER_MM).abs() <= 3.);
    assert!(((ink.3 - ink.1) as f32 - h * DOTS_PER_MM).abs() <= 3.);
}

#[test]
fn code_outside_printable_area_reports_error() {
    let mut doc = Document::default();
    doc.insert(
        Rect {
            x: 0.,
            y: 5.,
            w: 12.,
            h: 12.,
        },
        Content::Qr("TEST".into()),
    );
    let output = Rasterizer::default().render(&doc).unwrap();
    assert_eq!(output.code_errors.len(), 1);
    assert!(output.paper.pixels().all(|pixel| pixel[0] == 255));
}

#[test]
fn save_open_atomically_round_trips_document() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("test.bandwerk");
    let mut doc = Template::Test.document();
    storage::save_document(&file, &doc).unwrap();
    assert_eq!(storage::open_document(&file).unwrap(), doc);
    doc.manual_length = Some(68.);
    let Content::Text { italic, .. } = &mut doc.objects[0].content else {
        panic!("Die Testvorlage beginnt mit einem Textobjekt.");
    };
    *italic = true;
    storage::save_document(&file, &doc).unwrap();
    assert_eq!(storage::open_document(&file).unwrap(), doc);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

fn timeouts() -> Timeouts {
    Timeouts {
        connect: Duration::from_secs(2),
        status: Duration::from_secs(2),
        write: Duration::from_secs(2),
        print: Duration::from_secs(2),
    }
}

async fn read_query(stream: &mut TcpStream) {
    let mut bytes = [0; 3];
    stream.read_exact(&mut bytes).await.unwrap();
    assert_eq!(bytes, QUERY);
}

#[tokio::test]
async fn status_accepts_fragmented_tcp_frames() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let peer = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        read_query(&mut stream).await;
        for chunk in status_frame(24, 0, 0).chunks(3) {
            stream.write_all(chunk).await.unwrap();
        }
    });
    let status = network::status(addr, timeouts()).await.unwrap();
    assert_eq!(status.width, 24);
    peer.await.unwrap();
}

#[tokio::test]
async fn band_mismatch_prevents_raster_transmission() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let peer = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        read_query(&mut stream).await;
        stream.write_all(&status_frame(12, 0, 0)).await.unwrap();
        let mut received = Vec::new();
        stream.read_to_end(&mut received).await.unwrap();
        assert!(received.is_empty());
    });
    let page = RasterPage::from_physical(Tape::Mm24, &paper(Tape::Mm24)).unwrap();
    assert!(matches!(
        network::print(addr, &page, 1, Cut::Full, timeouts(), |_| panic!()).await,
        Err(NetworkError::Protocol(ProtocolError::WrongWidth { .. }))
    ));
    peer.await.unwrap();
}

#[tokio::test]
async fn chained_pages_wait_for_completion_then_use_final_feed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let page = RasterPage::from_physical(Tape::Mm24, &paper(Tape::Mm24)).unwrap();
    let first = page.encode(true, false, Cut::Half, 1);
    let last = page.encode(false, true, Cut::Half, 1);
    assert_eq!(first.last(), Some(&0x0c));
    assert_eq!(&first[219..223], &[0x1b, b'i', b'M', 0x00]);
    assert_eq!(&last[17..21], &[0x1b, b'i', b'M', 0x40]);
    assert_eq!(last.last(), Some(&0x1a));
    let peer = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        for (index, expected) in [first, last].into_iter().enumerate() {
            read_query(&mut stream).await;
            stream.write_all(&status_frame(24, 0, 0)).await.unwrap();
            let mut payload = vec![0; expected.len()];
            stream.read_exact(&mut payload).await.unwrap();
            assert_eq!(payload, expected);
            stream.write_all(&status_frame(24, 6, 1)).await.unwrap();
            stream.write_all(&status_frame(24, 1, 1)).await.unwrap();
            if index == 0 {
                stream.write_all(&status_frame(24, 6, 0)).await.unwrap();
            }
        }
    });
    let mut progress = Vec::new();
    network::print(addr, &page, 2, Cut::Half, timeouts(), |count| {
        progress.push(count)
    })
    .await
    .unwrap();
    assert_eq!(progress, [1, 2]);
    peer.await.unwrap();
}

#[tokio::test]
async fn disconnect_after_data_is_uncertain_and_never_retried() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let page = RasterPage::from_physical(Tape::Mm24, &paper(Tape::Mm24)).unwrap();
    let bytes = page.encode(true, true, Cut::Full, 1).len();
    let peer = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        read_query(&mut stream).await;
        stream.write_all(&status_frame(24, 0, 0)).await.unwrap();
        stream.read_exact(&mut vec![0; bytes]).await.unwrap();
        drop(stream);
        assert!(
            tokio::time::timeout(Duration::from_millis(100), listener.accept())
                .await
                .is_err()
        );
    });
    let result = network::print(addr, &page, 2, Cut::Full, timeouts(), |_| panic!()).await;
    assert!(matches!(result, Err(NetworkError::Uncertain(_))));
    peer.await.unwrap();
}

#[tokio::test]
async fn missing_status_returns_timeout() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let peer = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        read_query(&mut stream).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
    });
    let limits = Timeouts {
        status: Duration::from_millis(50),
        ..timeouts()
    };
    assert!(matches!(
        network::status(addr, limits).await,
        Err(NetworkError::Timeout(_))
    ));
    peer.abort();
}

// SNMP status captured with 36 mm laminated tape. Only byte 19 changed during printing.
const READY_36: [u8; 32] = [
    0x80, 0x20, 0x42, 0x30, 0x6f, 0x30, 0x04, 0x00, 0x00, 0x00, 0x24, 0x01, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

#[tokio::test]
async fn snmp_status_and_raw_print_use_separate_channels() {
    let status = Status::parse(&READY_36).unwrap();
    assert_eq!(status.detected_tape(), Some(Tape::Mm36));
    assert!(matches!(
        status.preflight(Tape::Mm24, Cut::Full),
        Err(ProtocolError::WrongWidth { .. })
    ));
    let mut printing = READY_36;
    printing[19] = 1;
    let (result, confirmed) = print_with_snmp_phase(printing).await;
    result.unwrap();
    assert_eq!(confirmed, vec![1]);
}

#[tokio::test]
async fn snmp_feed_or_open_cover_does_not_confirm_a_print() {
    for (phase, number) in [(0, 1), (1, 20)] {
        let mut frame = READY_36;
        frame[18] = 6;
        frame[19] = phase;
        frame[21] = number;
        let (result, confirmed) = print_with_snmp_phase(frame).await;
        assert!(
            matches!(result, Err(NetworkError::SentUnconfirmed(1))),
            "{result:?}"
        );
        assert!(confirmed.is_empty());
    }
}

async fn print_with_snmp_phase(during_job: [u8; 32]) -> (Result<(), NetworkError>, Vec<u8>) {
    use snmp2::{MessageType, Oid, Pdu, Value, Varbinds};
    use std::sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    };
    use tokio::net::UdpSocket;

    let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let device = network::Device {
        snmp: udp.local_addr().unwrap(),
        raw: tcp.local_addr().unwrap(),
        community: "test-community".into(),
    };
    let phase = Arc::new(AtomicU8::new(0));
    let state = phase.clone();
    let snmp = tokio::spawn(async move {
        let oid = [1, 3, 6, 1, 4, 1, 2435, 3, 3, 9, 1, 6, 1, 0];
        let mut input = [0; 512];
        loop {
            let (length, sender) = udp.recv_from(&mut input).await.unwrap();
            let mut answer = Pdu::from_bytes(&input[..length]).unwrap();
            assert!(matches!(answer.message_type, MessageType::GetRequest));
            assert_eq!(answer.community, b"test-community");
            let (requested, value) = answer.varbinds.next().unwrap();
            assert_eq!(requested, Oid::from(&oid).unwrap());
            assert!(matches!(value, Value::Null));
            let busy = state
                .compare_exchange(1, 2, Ordering::AcqRel, Ordering::Acquire)
                .is_ok();
            let response = if busy { during_job } else { READY_36 };
            // One BER VarBind for the Brother OID with a 32-byte OCTET STRING value.
            let mut binding = vec![
                0x30, 50, 0x06, 14, 0x2b, 6, 1, 4, 1, 0x93, 3, 3, 3, 9, 1, 6, 1, 0, 0x04, 32,
            ];
            binding.extend(response);
            answer.message_type = MessageType::Response;
            answer.varbinds = Varbinds::from_bytes(&binding);
            udp.send_to(&answer.to_bytes().unwrap(), sender)
                .await
                .unwrap();
        }
    });
    let page = RasterPage::from_physical(Tape::Mm36, &paper(Tape::Mm36)).unwrap();
    let mut expected = page.encode(true, true, Cut::Full, 1);
    expected[209] &= 0x7f;
    let receiver = tokio::spawn(async move {
        let (mut stream, _) = tcp.accept().await.unwrap();
        let mut payload = Vec::new();
        stream.read_to_end(&mut payload).await.unwrap();
        assert_eq!(payload, expected);
        phase.store(1, Ordering::Release);
    });
    let mut confirmed = Vec::new();
    let limits = Timeouts {
        print: Duration::from_millis(650),
        ..timeouts()
    };
    let result = network::print_device(&device, &page, 1, Cut::Full, false, limits, |n| {
        confirmed.push(n)
    })
    .await;
    receiver.await.unwrap();
    snmp.abort();
    (result, confirmed)
}

#[tokio::test]
async fn manual_confirmation_does_not_override_an_incomplete_raw_reply() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let device = network::Device {
        raw: addr,
        snmp: addr,
        community: String::new(),
    };
    let page = RasterPage::from_physical(Tape::Mm24, &paper(Tape::Mm24)).unwrap();
    let limits = Timeouts {
        status: Duration::from_millis(200),
        ..timeouts()
    };
    for close in [true, false] {
        let peer = async {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_query(&mut stream).await;
            stream
                .write_all(&status_frame(12, 0, 0)[..12])
                .await
                .unwrap();
            if close {
                stream.shutdown().await.unwrap();
            }
            let mut data = Vec::new();
            stream.read_to_end(&mut data).await.unwrap();
            assert!(data.is_empty());
        };
        let job = network::print_device(&device, &page, 1, Cut::Full, true, limits, |_| panic!());
        let (result, ()) = tokio::join!(job, peer);
        assert!(
            matches!(
                result,
                Err(NetworkError::Protocol(ProtocolError::InvalidStatus))
            ),
            "{result:?}"
        );
    }
    // A manual fallback would have opened another connection for the print data.
    let listener = listener.into_std().unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[tokio::test]
async fn manual_fallback_sends_real_bytes_but_leaves_output_unconfirmed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let page = RasterPage::from_physical(Tape::Mm24, &paper(Tape::Mm24)).unwrap();
    let mut expected = page.encode(true, true, Cut::Full, 1);
    expected[209] &= 0x7f;
    let peer = tokio::spawn(async move {
        let (mut status_stream, _) = listener.accept().await.unwrap();
        read_query(&mut status_stream).await;
        drop(status_stream);
        let (mut print_stream, _) = listener.accept().await.unwrap();
        let mut data = Vec::new();
        print_stream.read_to_end(&mut data).await.unwrap();
        assert_eq!(data, expected);
    });
    let device = network::Device {
        raw: addr,
        snmp: addr,
        community: String::new(),
    };
    assert!(matches!(
        network::print_device(&device, &page, 1, Cut::Full, true, timeouts(), |_| panic!()).await,
        Err(NetworkError::SentUnconfirmed(1))
    ));
    peer.await.unwrap();
}

#[test]
fn bundled_font_respects_bold_weight() {
    let mut doc = Template::Ordner.document();
    let mut rasterizer = Rasterizer::default();
    let regular = rasterizer.render(&doc).unwrap().paper;
    if let Content::Text { bold, .. } = &mut doc.objects[0].content {
        *bold = true;
    }
    let bold = rasterizer.render(&doc).unwrap().paper;
    assert_ne!(regular, bold);
    assert!(
        bold.pixels().filter(|pixel| pixel[0] == 0).count()
            > regular.pixels().filter(|pixel| pixel[0] == 0).count()
    );
}

#[test]
fn italic_changes_the_raster_at_both_weights_and_defaults_off_for_older_documents() {
    let mut doc = Template::Ordner.document();
    let mut legacy = serde_json::to_value(&doc).unwrap();
    legacy["objects"][0]["content"]["Text"]
        .as_object_mut()
        .unwrap()
        .remove("italic");
    assert_eq!(serde_json::from_value::<Document>(legacy).unwrap(), doc);

    let mut rasterizer = Rasterizer::default();
    let mut renders = Vec::new();
    for (weight, slanted) in [(false, false), (false, true), (true, false), (true, true)] {
        let Content::Text { bold, italic, .. } = &mut doc.objects[0].content else {
            panic!("Die Ordnervorlage beginnt mit einem Textobjekt.");
        };
        *bold = weight;
        *italic = slanted;
        let paper = rasterizer.render(&doc).unwrap().paper;
        assert!(paper.pixels().any(|pixel| pixel[0] == 0));
        assert!(renders.iter().all(|other| other != &paper));
        renders.push(paper);
    }
}

fn discovered(address: &str, identity: &str) -> bandwerk::network::FoundPrinter {
    bandwerk::network::FoundPrinter {
        address: address.parse().unwrap(),
        name: "Brother PT-P900W".into(),
        identity: Some(identity.into()),
        status: None,
    }
}

#[test]
fn discovery_selects_only_a_unique_printer_and_tracks_its_dhcp_address() {
    let first = discovered("192.168.1.23", "mac:008077112233");
    let second = discovered("192.168.1.29", "mac:008077445566");
    let mut settings = bandwerk::storage::Settings::default();

    assert!(!settings.reconcile_discovery(&[first.clone(), second.clone()]));
    assert_eq!(settings.selected, None);
    assert!(settings.reconcile_discovery(std::slice::from_ref(&first)));
    assert_eq!(settings.selected, Some(first.address));

    let moved = discovered("192.168.1.54", "mac:008077112233");
    assert!(settings.reconcile_discovery(&[second, moved.clone()]));
    assert_eq!(settings.selected, Some(moved.address));
    assert_eq!(settings.profiles.len(), 1);
    assert_eq!(settings.profiles[0].address, moved.address);
}

#[test]
fn discovery_does_not_replace_a_selected_printer_with_a_different_identity() {
    let first = discovered("192.168.1.23", "mac:008077112233");
    let different_address = discovered("192.168.1.29", "mac:008077445566");
    let reused_address = discovered("192.168.1.23", "mac:008077445566");
    let mut settings = bandwerk::storage::Settings::default();
    settings.select_discovered(&first);

    assert!(!settings.reconcile_discovery(&[different_address]));
    assert_eq!(settings.selected, Some(first.address));
    assert!(settings.reconcile_discovery(std::slice::from_ref(&reused_address)));
    assert_eq!(settings.selected, None);
    assert!(!settings.reconcile_discovery(&[reused_address]));
    assert_eq!(settings.selected, None);
}
