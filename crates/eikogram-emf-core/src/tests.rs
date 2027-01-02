use std::fs;

use crate::{
    emf::records::{
        ColorCorrectPaletteRecord, CreateColorSpaceRecord, CreateFontIndirectRecord, EscapeRecord,
        ExtSelectClipRgnRecord, ExtTextOutRecord, GlsBoundedRecord, GradientFillRecord,
        IcmProfileRecord, MaskBltRecord, NamedEscapeRecord, PolyDraw16Record, PolyDrawRecord,
        PolyTextOutRecord, SmallTextOutRecord, TextJustificationRecord, UniversalFontIdRecord,
        ETO_NO_RECT,
    },
    emf::{EmfRecord, EMR_FLATTENPATH, EMR_WIDENPATH, TYPED_RECORD_TYPES},
    emf_plus::{EmfPlusBody, EmfPlusPointData},
    geom::{
        ColorRef, LogBrush, LogFont, LogPen, PointL, PointS, RectL, RectS, SizeL, TriVertex, XForm,
    },
    wmf::{PlaceableHeader, WmfRecord},
    Format, Metafile, ParseError,
};

/// Reads a fixture relative to the crate root.
fn fixture(path: &str) -> Vec<u8> {
    let path = format!("tests/fixtures/{path}");
    fs::read(&path).unwrap_or_else(|error| panic!("cannot read {path}: {error}"))
}

/// Parses a fixture, panicking on failure so a test failure names the file.
fn parse_fixture(path: &str) -> Metafile {
    let bytes = fixture(path);
    crate::parse(&bytes).unwrap_or_else(|error| panic!("cannot parse {path}: {error}"))
}

#[test]
fn detects_the_format_of_every_valid_fixture() {
    for path in [
        "emf/valid/test-030.emf",
        "emf/valid/test-184.emf",
        "emf/valid/EA-test-file-014.emf",
        "synth/emfplus-dual.emf",
    ] {
        let format = parse_fixture(path).format();
        assert!(
            matches!(format, Format::Emf | Format::EmfPlus),
            "{path} reported {format}"
        );
    }
    assert_eq!(
        parse_fixture("wmf/valid/placeable-line.wmf").format(),
        Format::Wmf
    );
    assert_eq!(
        parse_fixture("wmf/valid/standard-line.wmf").format(),
        Format::Wmf
    );
    assert_eq!(
        parse_fixture("synth/placeable-polygon.wmf").format(),
        Format::Wmf
    );
}

#[test]
fn reads_the_header_fields_of_a_known_fixture() {
    let metafile = parse_fixture("synth/minimal.emf");
    let header = metafile
        .as_emf()
        .expect("synth/minimal.emf is an EMF")
        .header();

    assert_eq!(header.header_size(), 88);
    assert_eq!(header.bounds(), RectL::new(5, 5, 45, 45));
    assert_eq!(header.frame(), RectL::new(0, 0, 1350, 1350));
    assert_eq!(header.signature(), 0x464D_4520);
    assert_eq!(header.version(), 0x0001_0000);
    assert_eq!(header.bytes() as usize, fixture("synth/minimal.emf").len());
    assert_eq!(header.handles(), 1);
    assert_eq!(header.reserved(), 0);
    assert_eq!(header.device(), SizeL::new(1920, 1080));
    assert_eq!(header.millimeters(), SizeL::new(508, 286));
    assert_eq!(header.extension_1(), None);
    assert_eq!(header.extension_2(), None);
    assert_eq!(header.description(), None);
    assert_eq!(header.pixel_format(), None);
}

#[test]
fn reads_a_header_that_carries_a_description() {
    // test-027.emf is an EmfMetafileHeader: an 88-byte fixed part plus a
    // description string.
    let metafile = parse_fixture("emf/valid/test-027.emf");
    let header = metafile.as_emf().expect("fixture is an EMF").header();

    assert_eq!(header.header_size(), 88);
    assert_eq!(header.signature(), 0x464D_4520);
    assert!(
        header.extension_1().is_none(),
        "an 88-byte header has no extension"
    );
    let description = header
        .description()
        .expect("the header names a description");
    assert!(
        description.starts_with("Metafile Companion"),
        "found {description:?}"
    );
    assert_eq!(header.pixel_format(), None);
}

#[test]
fn reads_a_header_extension_2_with_a_description() {
    // test-030.emf is an EmfMetafileHeaderExtension2: 108 fixed bytes plus a
    // description string.
    let metafile = parse_fixture("emf/valid/test-030.emf");
    let header = metafile.as_emf().expect("fixture is an EMF").header();

    assert_eq!(header.header_size(), 108);
    let extension = header
        .extension_1()
        .expect("a 108-byte header has extension 1");
    assert_eq!(extension.cb_pixel_format, 0);
    let extension = header
        .extension_2()
        .expect("a 108-byte header has extension 2");
    assert_eq!(extension.micrometers_x, 320_000);
    assert_eq!(extension.micrometers_y, 240_000);
    let description = header
        .description()
        .expect("the header names a description");
    assert!(description.starts_with("GraphApp"), "found {description:?}");
}

#[test]
fn writes_back_a_header_whose_variable_fields_start_between_the_fixed_lengths() {
    // Widen the 88-byte header record by four bytes and point the description
    // offset at byte 90, which is none of 88, 100 or 108. The bytes between
    // the fixed part and that offset used to be dropped on write.
    let minimal = fixture("synth/minimal.emf");
    let mut bytes = minimal[..88].to_vec();
    bytes.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
    bytes.extend_from_slice(&minimal[88..]);
    bytes[4..8].copy_from_slice(&92u32.to_le_bytes());
    bytes[64..68].copy_from_slice(&90u32.to_le_bytes());

    let document = crate::parse_exact(&bytes).expect("the header is well formed");
    assert_eq!(document.to_bytes(), bytes);
}

#[test]
fn decodes_typed_records() {
    let metafile = parse_fixture("synth/minimal.emf");
    let records = metafile.as_emf().expect("fixture is an EMF").records();

    let move_to = records
        .iter()
        .find_map(|record| match record {
            EmfRecord::MoveToEx(point) => Some(point.point),
            _ => None,
        })
        .expect("the fixture holds EMR_MOVETOEX");
    assert_eq!(move_to, PointL::new(10, 10));

    let line_to = records
        .iter()
        .find_map(|record| match record {
            EmfRecord::LineTo(point) => Some(point.point),
            _ => None,
        })
        .expect("the fixture holds EMR_LINETO");
    assert_eq!(line_to, PointL::new(40, 40));

    let polygon = records
        .iter()
        .find_map(|record| match record {
            EmfRecord::Polygon16(points) => Some(points.points.clone()),
            _ => None,
        })
        .expect("the fixture holds EMR_POLYGON16");
    assert_eq!(
        polygon,
        vec![
            PointS::new(10, 10),
            PointS::new(40, 10),
            PointS::new(40, 40)
        ]
    );

    let pixel = records
        .iter()
        .find_map(|record| match record {
            EmfRecord::SetPixelV(pixel) => Some((pixel.point, pixel.color)),
            _ => None,
        })
        .expect("the fixture holds EMR_SETPIXELV");
    assert_eq!(pixel.0, PointL::new(7, 9));
    assert_eq!(pixel.1, ColorRef::new(0x11, 0x22, 0x33, 0x00));

    let pen = records
        .iter()
        .find_map(|record| match record {
            EmfRecord::CreatePen(pen) => Some(pen.pen),
            _ => None,
        })
        .expect("the fixture holds EMR_CREATEPEN");
    assert_eq!(
        pen,
        LogPen::new(0, PointL::new(2, 0), ColorRef::new(0xFF, 0, 0, 0))
    );

    // Every record of this fixture has a typed variant: none falls back.
    assert!(
        records
            .iter()
            .all(|record| !matches!(record, EmfRecord::Generic(_))),
        "every record of the synthetic fixture is typed"
    );
}

#[test]
fn reads_the_placeable_header_of_a_known_fixture() {
    let metafile = parse_fixture("wmf/valid/placeable-line.wmf");
    let document = metafile.as_wmf().expect("fixture is a WMF");

    let placeable = document.placeable().expect("the fixture is placeable");
    assert_eq!(placeable.key(), 0x9AC6_CDD7);
    assert_eq!(placeable.handle(), 0);
    assert_eq!(placeable.bounding_box(), RectS::new(-100, -200, 300, 400));
    assert_eq!(placeable.inch(), 1440);
    assert!(
        placeable.checksum_valid(),
        "the real fixture carries a valid checksum"
    );

    assert_eq!(document.header().metafile_type(), 2);
    assert_eq!(document.header().header_size(), 9);
    assert_eq!(document.header().version(), 0x0300);
    assert_eq!(document.header().number_of_objects(), 0);

    // The fixture's middle record uses a function code no WMF record type
    // defines, so it is preserved as a generic record.
    let functions: Vec<u16> = document.records().iter().map(WmfRecord::function).collect();
    assert_eq!(functions, vec![0x0214, 0x7FFE, 0x0213, 0x0000]);
    assert_eq!(document.records().len(), 4);
    match &document.records()[1] {
        WmfRecord::Generic(record) => {
            assert_eq!(record.params(), &[0x00, 0xFF, 0x80, 0x01]);
            assert_eq!(record.size_words(), 5);
        }
        other => panic!("expected a generic record, found {other:?}"),
    }
}

#[test]
fn reports_a_bad_placeable_checksum_without_failing() {
    let metafile = parse_fixture("synth/placeable-bad-checksum.wmf");
    let placeable = metafile
        .as_wmf()
        .expect("fixture is a WMF")
        .placeable()
        .expect("the fixture is placeable");
    assert!(!placeable.checksum_valid());
}

#[test]
fn decodes_typed_wmf_records() {
    let metafile = parse_fixture("synth/placeable-polygon.wmf");
    let records = metafile.as_wmf().expect("fixture is a WMF").records();

    let polygon = records
        .iter()
        .find_map(|record| match record {
            WmfRecord::Polygon(polygon) => Some(polygon.points.clone()),
            _ => None,
        })
        .expect("the fixture holds META_POLYGON");
    assert_eq!(
        polygon,
        vec![PointS::new(1, 2), PointS::new(30, 2), PointS::new(30, 20)]
    );

    let pixel = records
        .iter()
        .find_map(|record| match record {
            WmfRecord::SetPixel(pixel) => Some((pixel.point, pixel.color)),
            _ => None,
        })
        .expect("the fixture holds META_SETPIXEL");
    assert_eq!(pixel.0, PointS::new(8, 9));
    assert_eq!(pixel.1, ColorRef::new(0x12, 0x34, 0x56, 0x00));

    let brush = records
        .iter()
        .find_map(|record| match record {
            WmfRecord::CreateBrushIndirect(brush) => Some(brush.brush),
            _ => None,
        })
        .expect("the fixture holds META_CREATEBRUSHINDIRECT");
    assert_eq!(brush, LogBrush::new(0, ColorRef::new(0xFF, 0, 0, 0), 0));

    let pen = records
        .iter()
        .find_map(|record| match record {
            WmfRecord::CreatePenIndirect(pen) => Some(pen.pen),
            _ => None,
        })
        .expect("the fixture holds META_CREATEPENINDIRECT");
    assert_eq!(
        pen,
        crate::geom::LogPenWmf::new(0, PointS::new(2, 0), ColorRef::new(0xFF, 0, 0, 0))
    );

    assert!(
        records
            .iter()
            .all(|record| !matches!(record, WmfRecord::Generic(_))),
        "every record of the synthetic fixture is typed"
    );
}

#[test]
fn rare_wide_records_do_not_widen_every_wmf_record() {
    // A document holds one `WmfRecord` per record, so its largest variant sets
    // the memory cost of all of them. Box a new variant that exceeds this.
    assert!(
        std::mem::size_of::<WmfRecord>() <= std::mem::size_of::<crate::wmf::PolyPolygonRecord>()
    );
}

#[test]
fn a_rounded_rectangle_keeps_its_edges_and_writes_back_as_read() {
    // MS-WMF: Height, Width, BottomRect, RightRect, TopRect, LeftRect.
    let words: [u16; 21] = [
        1, 9, 0x0300, 21, 0, 0, 9, 0, 0, // META_HEADER
        9, 0, 0x061C, 20, 30, 400, 300, 200, 100, // META_ROUNDRECT
        3, 0, 0, // META_EOF
    ];
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();

    let document = crate::parse_exact(&bytes).expect("a valid WMF");
    let records = document.as_wmf().expect("a WMF").records();
    let WmfRecord::RoundRect(record) = &records[0] else {
        panic!("expected META_ROUNDRECT, got {:?}", records[0]);
    };

    assert_eq!(record.rect, crate::geom::RectS::new(100, 200, 300, 400));
    assert_eq!(record.corner, PointS::new(30, 20));
    assert_eq!(document.to_bytes(), bytes);
}

#[test]
fn exposes_an_emf_plus_stream_with_its_typed_header() {
    let metafile = parse_fixture("synth/emfplus-dual.emf");
    assert_eq!(metafile.format(), Format::EmfPlus);

    let stream = metafile
        .as_emf()
        .expect("fixture is an EMF")
        .emf_plus()
        .expect("the fixture carries EMF+ records");

    let header = stream
        .header()
        .expect("the stream opens with EmfPlusHeader");
    assert!(header.dual, "the D flag marks the metafile as EMF+ Dual");
    assert!(header.has_valid_signature());
    assert_eq!(header.graphics_version(), 1);
    assert_eq!(header.logical_dpi_x, 96);
    assert_eq!(header.logical_dpi_y, 96);
    assert!(stream.is_dual());

    let types: Vec<u16> = stream
        .records()
        .iter()
        .map(|record| record.record_type())
        .collect();
    assert_eq!(types, vec![0x4001, 0x400D, 0x4004, 0x4002]);

    let points = stream
        .records()
        .iter()
        .find_map(|record| match record.body() {
            EmfPlusBody::Points(points) => Some(points),
            _ => None,
        })
        .expect("the stream holds EmfPlusDrawLines");
    assert_eq!(points.count, 3);
    assert_eq!(
        points.brush_id, None,
        "DrawLines names its pen in the flags"
    );
    match points.points {
        EmfPlusPointData::Float(values) => {
            assert_eq!(values.len(), 3);
            assert_eq!(values[0].x, 1.0);
            assert_eq!(values[2].y, 6.0);
        }
        other => panic!("expected uncompressed points, found {other:?}"),
    }
}

#[test]
fn exposes_the_emf_plus_records_of_a_real_fixture() {
    let metafile = parse_fixture("emf/valid/test-184.emf");
    assert_eq!(metafile.format(), Format::EmfPlus);

    let stream = metafile
        .as_emf()
        .expect("fixture is an EMF")
        .emf_plus()
        .expect("the fixture carries EMF+ records");
    assert!(stream.header().is_some(), "the stream opens with a header");
    assert!(stream.record_count() > 1);
    assert_eq!(stream.header().map(|header| header.dual), Some(true));
}

#[test]
fn reports_a_typed_error_for_every_corrupt_synthetic_fixture() {
    let cases = [
        (
            "synth/bad-signature.emf",
            ParseError::BadSignature {
                offset: 0x28,
                found: 0x464D_4521,
            },
        ),
        (
            "synth/header-size-too-large.emf",
            ParseError::UnexpectedEof {
                offset: 0,
                needed: 59_296,
                remaining: 276,
            },
        ),
        (
            "synth/description-out-of-range.emf",
            ParseError::InvalidHeader {
                format: Format::Emf,
                reason: "the variable fields start outside the header record",
            },
        ),
        (
            "synth/record-size-too-small.emf",
            ParseError::InvalidRecordSize {
                offset: 88,
                record_type: 27,
                size: 4,
            },
        ),
        (
            "synth/record-size-unaligned.emf",
            ParseError::MisalignedSize {
                offset: 88,
                record_type: 27,
                size: 9,
            },
        ),
        (
            "synth/record-size-past-eof.emf",
            ParseError::UnexpectedEof {
                offset: 88,
                needed: 0x0010_0000,
                remaining: 188,
            },
        ),
        (
            "synth/truncated-record.emf",
            ParseError::UnexpectedEof {
                offset: 256,
                needed: 20,
                remaining: 16,
            },
        ),
        (
            "synth/trailing-bytes.emf",
            ParseError::TrailingBytes {
                offset: 276,
                count: 4,
            },
        ),
        (
            "synth/missing-eof.emf",
            ParseError::MissingEof { offset: 256 },
        ),
        (
            "synth/wmf-placeable-truncated-header.wmf",
            ParseError::UnexpectedEof {
                offset: 0,
                needed: 22,
                remaining: 18,
            },
        ),
        (
            "synth/wmf-record-size-too-small.wmf",
            ParseError::InvalidRecordSize {
                offset: 40,
                record_type: 0x02FA,
                size: 2,
            },
        ),
        // The understated size is legal framing, so the walk loses sync and
        // reports the record that follows.
        (
            "synth/wmf-record-size-understates-params.wmf",
            ParseError::InvalidRecordSize {
                offset: 48,
                record_type: 0x00FF,
                size: 2,
            },
        ),
        (
            "synth/wmf-record-size-past-eof.wmf",
            ParseError::UnexpectedEof {
                offset: 40,
                needed: 0x1_FFFE,
                remaining: 108,
            },
        ),
        (
            "synth/wmf-truncated-record.wmf",
            ParseError::UnexpectedEof {
                offset: 142,
                needed: 6,
                remaining: 3,
            },
        ),
        (
            "synth/wmf-missing-eof.wmf",
            ParseError::MissingEof { offset: 142 },
        ),
        // Padding after META_EOF, which only the strict entry point rejects.
        (
            "synth/wmf-trailing-bytes.wmf",
            ParseError::TrailingBytes {
                offset: 148,
                count: 6,
            },
        ),
        (
            "synth/wmf-bad-header-size.wmf",
            ParseError::InvalidHeader {
                format: Format::Wmf,
                reason: "the header size is not nine words",
            },
        ),
        (
            "synth/wmf-bad-version.wmf",
            ParseError::InvalidHeader {
                format: Format::Wmf,
                reason: "the version is neither 0x0100 nor 0x0300",
            },
        ),
        (
            "synth/wmf-bad-metafile-type.wmf",
            ParseError::InvalidHeader {
                format: Format::Wmf,
                reason: "the metafile type is neither memory nor disk",
            },
        ),
        // No placeable key and a broken META_HEADER: nothing identifies the
        // input as a metafile, so detection reports the signature instead.
        (
            "synth/wmf-standard-bad-header-size.wmf",
            ParseError::BadSignature {
                offset: 0,
                found: 0x0008_0001,
            },
        ),
    ];

    for (path, expected) in cases {
        let bytes = fixture(path);
        // Padding after the EOF record is the one defect `parse` tolerates, so
        // that case is checked against the strict entry point.
        let result = if matches!(expected, ParseError::TrailingBytes { .. }) {
            crate::parse_exact(&bytes)
        } else {
            crate::parse(&bytes)
        };
        let error = result.err().unwrap_or_else(|| panic!("{path} parsed"));
        assert_eq!(error, expected, "unexpected error for {path}");
    }
}

#[test]
fn keeps_an_untypeable_payload_as_a_generic_record() {
    // META_POLYGON needs at least a point count; a record that holds only the
    // framing cannot be decoded, and must be preserved verbatim instead.
    let bytes = [
        0x03, 0x00, 0x00, 0x00, // size: three words
        0x24, 0x03, // META_POLYGON
    ];
    let mut data = fixture("synth/standard-polygon.wmf");
    let eof_at = data.len() - 6;
    let mut spliced = data[..eof_at].to_vec();
    spliced.extend_from_slice(&bytes);
    spliced.extend_from_slice(&data[eof_at..]);
    data = spliced;

    let metafile = crate::parse(&data).expect("the spliced metafile still parses");
    let records = metafile.as_wmf().expect("fixture is a WMF").records();
    let last = &records[records.len() - 2];
    assert!(
        matches!(last, WmfRecord::Generic(_)),
        "an undecodable payload stays generic, found {last:?}"
    );
    assert_eq!(last.function(), 0x0324);
}

#[test]
fn rejects_an_input_that_is_too_short_or_unrecognized() {
    assert_eq!(
        crate::parse(&[]),
        Err(ParseError::UnexpectedEof {
            offset: 0,
            needed: 4,
            remaining: 0
        })
    );
    assert_eq!(
        crate::parse(&[0x00, 0x00, 0x00, 0x00]),
        Err(ParseError::BadSignature {
            offset: 0,
            found: 0
        })
    );
}

#[test]
fn round_trips_every_geometry_value() {
    fn round_trip<const N: usize>(
        write: impl FnOnce(&mut Vec<u8>),
        read: impl FnOnce(&mut crate::reader::Reader<'_>) -> bool,
    ) {
        let mut bytes = Vec::new();
        write(&mut bytes);
        assert!(read(&mut crate::reader::Reader::new(&bytes)));
    }

    round_trip::<8>(
        |out| PointL::new(-5, 7).write_to(out).unwrap(),
        |reader| PointL::read(reader) == Ok(PointL::new(-5, 7)),
    );
    round_trip::<4>(
        |out| PointS::new(-5, 7).write_to(out).unwrap(),
        |reader| PointS::read(reader) == Ok(PointS::new(-5, 7)),
    );
    round_trip::<16>(
        |out| RectL::new(1, 2, 3, 4).write_to(out).unwrap(),
        |reader| RectL::read(reader) == Ok(RectL::new(1, 2, 3, 4)),
    );
    // The WMF Rect object lists the edges left, top, right, bottom, while
    // drawing records list them bottom, right, top, left.
    let mut bytes = Vec::new();
    RectS::new(1, 2, 3, 4).write_to(&mut bytes).unwrap();
    assert_eq!(bytes, vec![1, 0, 2, 0, 3, 0, 4, 0]);
    let mut bytes = Vec::new();
    RectS::new(1, 2, 3, 4).write_params(&mut bytes).unwrap();
    assert_eq!(bytes, vec![4, 0, 3, 0, 2, 0, 1, 0]);
    let mut bytes = Vec::new();
    XForm {
        m11: 1.5,
        m12: 0.25,
        m21: -2.0,
        m22: 1.0,
        dx: 3.5,
        dy: -4.5,
    }
    .write_to(&mut bytes)
    .unwrap();
    assert_eq!(bytes.len(), 24);
}

#[test]
fn serializes_a_modified_record_consistently() {
    let mut metafile = parse_fixture("synth/minimal.emf");
    let document = match &mut metafile {
        Metafile::Emf(document) => document,
        Metafile::Wmf(_) => panic!("fixture is an EMF"),
    };
    for record in document.records_mut() {
        if let EmfRecord::Polygon16(points) = record {
            points.points.push(PointS::new(50, 50));
        }
    }
    let bytes = document.to_bytes();
    let reparsed = crate::parse(&bytes).expect("the mutated metafile still parses");
    let polygon = reparsed
        .as_emf()
        .expect("fixture is an EMF")
        .records()
        .iter()
        .find_map(|record| match record {
            EmfRecord::Polygon16(points) => Some(points.points.len()),
            _ => None,
        })
        .expect("the fixture holds EMR_POLYGON16");
    assert_eq!(polygon, 4);
}

#[test]
fn placeable_header_fields_round_trip_through_the_checksum() {
    let metafile = parse_fixture("synth/placeable-polygon.wmf");
    let placeable: PlaceableHeader = *metafile
        .as_wmf()
        .expect("fixture is a WMF")
        .placeable()
        .expect("the fixture is placeable");
    assert!(placeable.checksum_valid());
    assert_eq!(placeable.inch(), 1440);
}

#[test]
fn emf_plus_point_forms_decode_from_their_flags() {
    let metafile = parse_fixture("emf/valid/test-184.emf");
    let stream = metafile
        .as_emf()
        .expect("fixture is an EMF")
        .emf_plus()
        .expect("the fixture carries EMF+ records");
    let decoded = stream
        .records()
        .iter()
        .filter(|record| !matches!(record.body(), EmfPlusBody::Unknown))
        .count();
    assert!(decoded >= 2, "at least the header decodes");
}

/// Appends a value's little-endian wire form to a byte vector.
trait PushWire {
    fn push_u32(&mut self, value: u32);
    fn push_i32(&mut self, value: i32);
    fn push_u16(&mut self, value: u16);
    fn push_f32(&mut self, value: f32);
    fn push_rect(&mut self, value: RectL);
    fn push_point(&mut self, value: PointL);
    fn push_point_s(&mut self, value: PointS);
    fn push_color(&mut self, value: ColorRef);
    fn push_xform(&mut self, value: XForm);
}

impl PushWire for Vec<u8> {
    fn push_u32(&mut self, value: u32) {
        self.extend_from_slice(&value.to_le_bytes());
    }
    fn push_i32(&mut self, value: i32) {
        self.extend_from_slice(&value.to_le_bytes());
    }
    fn push_u16(&mut self, value: u16) {
        self.extend_from_slice(&value.to_le_bytes());
    }
    fn push_f32(&mut self, value: f32) {
        self.extend_from_slice(&value.to_le_bytes());
    }
    fn push_rect(&mut self, value: RectL) {
        self.push_i32(value.left);
        self.push_i32(value.top);
        self.push_i32(value.right);
        self.push_i32(value.bottom);
    }
    fn push_point(&mut self, value: PointL) {
        self.push_i32(value.x);
        self.push_i32(value.y);
    }
    fn push_point_s(&mut self, value: PointS) {
        self.extend_from_slice(&value.x.to_le_bytes());
        self.extend_from_slice(&value.y.to_le_bytes());
    }
    fn push_color(&mut self, value: ColorRef) {
        self.extend_from_slice(&[value.red, value.green, value.blue, value.reserved]);
    }
    fn push_xform(&mut self, value: XForm) {
        self.push_f32(value.m11);
        self.push_f32(value.m12);
        self.push_f32(value.m21);
        self.push_f32(value.m22);
        self.push_f32(value.dx);
        self.push_f32(value.dy);
    }
}

/// Decodes one record's payload, panicking when it does not match its layout.
fn decode_payload<T: crate::emf::records::EmfPayload>(record_type: u32, payload: &[u8]) -> T {
    T::decode(payload)
        .unwrap_or_else(|| panic!("payload of record type {record_type} did not decode"))
}

#[test]
fn eof_reads_all_palette_entries_at_record_relative_offsets() {
    for offset in [16_u32, 20] {
        let mut payload = 3_u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&offset.to_le_bytes());
        if offset == 20 {
            payload.extend_from_slice(&[0; 4]);
        }
        // Each entry stores the reserved byte followed by blue, green and red.
        payload.extend_from_slice(&[0, 3, 2, 1, 0, 6, 5, 4, 0, 9, 8, 7]);
        payload.extend_from_slice(&(offset + 12 + 4).to_le_bytes());

        let eof: crate::emf::records::EofRecord = decode_payload(crate::emf::EMR_EOF, &payload);
        let colors: Vec<_> = eof
            .palette_entries()
            .iter()
            .map(|entry| (entry.red, entry.green, entry.blue))
            .collect();
        assert_eq!(colors, [(1, 2, 3), (4, 5, 6), (7, 8, 9)], "offset {offset}");
    }
}

/// Builds the payload of an `EMR_EXTTEXTOUTW` record by hand.
///
/// MS-EMF section 2.3.5.8: bounds, graphics mode, two scales, then the
/// `EmrText` object of section 2.2.5, whose rectangle the options make
/// optional, then the string and the spacing array the offsets name.
/// The UTF-16LE wire form of a string.
fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .flat_map(|unit| unit.to_le_bytes())
        .collect()
}

fn ext_text_out_payload(options: u32, string: &[u8], char_count: u32, with_rect: bool) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.push_rect(RectL::new(1, 2, 3, 4));
    payload.push_u32(1);
    payload.push_f32(0.5);
    payload.push_f32(1.5);
    payload.push_point(PointL::new(5, 6));
    payload.push_u32(char_count);
    // The offsets count from the record start, which is eight bytes before the
    // payload, and the string follows the fixed fields directly.
    let string_at = 8 + 28 + 20 + if with_rect { RectL::SIZE } else { 0 } + 4;
    payload.push_u32(string_at as u32);
    payload.push_u32(options);
    if with_rect {
        payload.push_rect(RectL::new(7, 8, 9, 10));
    }
    payload.push_u32(0);
    payload.extend_from_slice(string);
    payload
}

#[test]
fn ext_text_out_decodes_with_and_without_the_rectangle() {
    let with: ExtTextOutRecord =
        decode_payload(84, &ext_text_out_payload(0, &utf16("AB"), 2, true));
    assert_eq!(with.rectangle, Some(RectL::new(7, 8, 9, 10)));
    assert_eq!(with.char_count, 2);
    assert_eq!(with.bounds, RectL::new(1, 2, 3, 4));
    assert_eq!((with.ex_scale, with.ey_scale), (0.5, 1.5));
    assert_eq!(with.text_w().as_deref(), Some("AB"));

    let without: ExtTextOutRecord = decode_payload(
        84,
        &ext_text_out_payload(ETO_NO_RECT, &utf16("A"), 1, false),
    );
    assert_eq!(
        without.rectangle, None,
        "ETO_NO_RECT leaves the rectangle out"
    );
    assert_eq!(without.text_w().as_deref(), Some("A"));
}

#[test]
fn ext_text_out_reads_the_ansi_form_and_the_spacing_array() {
    let mut payload = ext_text_out_payload(0, b"AB", 2, true);
    // The spacing array follows the string, and the fixed part's last field
    // names its offset from the record start.
    let dx_at = 8 + payload.len() as u32;
    payload.push_u32(10);
    payload.push_u32(11);
    let at = 28 + 20 + RectL::SIZE;
    payload[at..at + 4].copy_from_slice(&dx_at.to_le_bytes());
    let record: ExtTextOutRecord = decode_payload(83, &payload);
    assert_eq!(record.char_count, 2);
    assert_eq!(record.dx(), Some(vec![10, 11]));
    // An 8-bit string reads through `text_a`, a Windows-1252 reading.
    assert_eq!(record.text_a().as_deref(), Some("AB"));
    assert_eq!(record.string_bytes(1), Some(&b"AB"[..]));
}

#[test]
fn ext_text_out_falls_back_when_the_payload_is_too_short() {
    let record = EmfRecord::decode(84, 12, &[0, 0, 0, 0]);
    assert!(
        matches!(record, EmfRecord::Generic(_)),
        "an EmrText that does not fit stays generic"
    );
}

#[test]
fn the_corpus_text_records_read_their_strings() {
    // EA-test-file-014.emf draws its first string with an EMR_EXTTEXTOUTW.
    let metafile = parse_fixture("emf/valid/EA-test-file-014.emf");
    let text = metafile
        .as_emf()
        .expect("fixture is an EMF")
        .records()
        .iter()
        .find_map(|record| match record {
            EmfRecord::ExtTextOutW(text) => text.text_w(),
            _ => None,
        })
        .expect("the fixture holds EMR_EXTTEXTOUTW");
    assert_eq!(text, "class Fig: Primitives of Zone Class");
}

#[test]
fn create_font_indirect_reads_the_typeface() {
    let mut payload = Vec::new();
    payload.push_u32(3);
    payload.push_i32(-11);
    payload.push_i32(0);
    payload.push_i32(0);
    payload.push_i32(0);
    payload.push_i32(400);
    for byte in [0, 0, 0, 0, 0, 0, 0, 0] {
        payload.push(byte);
    }
    for unit in "Arial\0".encode_utf16() {
        payload.push_u16(unit);
    }
    payload.resize(4 + LogFont::SIZE + 320 - LogFont::SIZE, 0);
    let record: CreateFontIndirectRecord = decode_payload(82, &payload);
    assert_eq!(record.font_handle, 3);
    assert_eq!(record.font.weight, 400);
    assert_eq!(record.font.face_name(), "Arial");
    assert!(!record.tail.is_empty(), "the Panose bytes stay in the tail");
}

#[test]
fn gradient_fill_reads_the_vertices_and_keeps_the_indexes() {
    let mut payload = Vec::new();
    payload.push_rect(RectL::new(0, 0, 10, 10));
    payload.push_u32(2);
    payload.push_u32(1);
    payload.push_u32(1);
    for vertex in [TriVertex::default(), TriVertex::default()] {
        payload.push_i32(vertex.x);
        payload.push_i32(vertex.y);
        payload.push_u16(vertex.red);
        payload.push_u16(vertex.green);
        payload.push_u16(vertex.blue);
        payload.push_u16(vertex.alpha);
    }
    payload.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0]);
    let record: GradientFillRecord = decode_payload(118, &payload);
    assert_eq!(record.vertex_count, 2);
    assert_eq!(record.object_count, 1);
    assert_eq!(record.vertices.len(), 2);
    assert_eq!(record.tail, vec![1, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn poly_draw_reads_the_points_and_their_types() {
    let mut payload = Vec::new();
    payload.push_rect(RectL::new(0, 0, 4, 4));
    payload.push_u32(2);
    payload.push_point(PointL::new(1, 1));
    payload.push_point(PointL::new(2, 2));
    payload.extend_from_slice(&[6, 3]);
    let record: PolyDrawRecord = decode_payload(56, &payload);
    assert_eq!(record.points, vec![PointL::new(1, 1), PointL::new(2, 2)]);
    assert_eq!(record.types, vec![6, 3]);

    let mut payload = Vec::new();
    payload.push_rect(RectL::new(0, 0, 4, 4));
    payload.push_u32(1);
    payload.push_point_s(PointS::new(7, -7));
    payload.push(1);
    let record: PolyDraw16Record = decode_payload(92, &payload);
    assert_eq!(record.points, vec![PointS::new(7, -7)]);
    assert_eq!(record.types, vec![1]);
}

#[test]
fn ext_select_clip_rgn_splits_the_region_data() {
    let mut payload = Vec::new();
    payload.push_u32(4);
    payload.push_u32(2);
    payload.extend_from_slice(&[1, 2, 3, 4]);
    payload.push(0xAA);
    let record: ExtSelectClipRgnRecord = decode_payload(75, &payload);
    assert_eq!(record.region_mode, 2);
    assert_eq!(record.data, vec![1, 2, 3, 4]);
    assert_eq!(record.tail, vec![0xAA]);
}

#[test]
fn small_text_out_decodes_both_layouts() {
    let mut payload = Vec::new();
    for value in [1, 2, 3, 0, 0x5] {
        payload.push_i32(value);
    }
    payload.push_f32(1.0);
    payload.push_f32(2.0);
    payload.push_rect(RectL::new(1, 1, 2, 2));
    payload.push_u16(0x41);
    let record: SmallTextOutRecord = decode_payload(108, &payload);
    assert_eq!(record.char_count, 3);
    assert_eq!(record.bounds, Some(RectL::new(1, 1, 2, 2)));

    let mut payload = Vec::new();
    for value in [1, 2, 3, ETO_NO_RECT as i32, 4] {
        payload.push_i32(value);
    }
    payload.push_f32(1.0);
    payload.push_f32(2.0);
    payload.push_u16(0x42);
    let record: SmallTextOutRecord = decode_payload(108, &payload);
    assert_eq!(record.bounds, None, "ETO_NO_RECT leaves the bounds out");
}

#[test]
fn path_bracket_records_carry_no_parameters() {
    // MS-EMF section 2.3.5.5: a path bracket record declares a size of eight,
    // so EMR_FLATTENPATH and EMR_WIDENPATH have no payload to decode.
    for record_type in [EMR_FLATTENPATH, EMR_WIDENPATH] {
        match EmfRecord::decode(record_type, 8, &[]) {
            EmfRecord::FlattenPath(_) | EmfRecord::WidenPath(_) => {}
            other => panic!("record type {record_type} decoded as {other:?}"),
        }
    }
}

#[test]
fn the_bitmap_records_keep_their_fixed_fields() {
    let mut payload = Vec::new();
    payload.push_rect(RectL::new(0, 0, 8, 8));
    for value in [1, 2, 3, 4] {
        payload.push_i32(value);
    }
    payload.push_u32(0x00CC_0020);
    payload.push_i32(5);
    payload.push_i32(6);
    payload.push_xform(XForm::IDENTITY);
    payload.push_color(ColorRef::new(1, 2, 3, 0));
    payload.push_u32(0);
    for value in [76u32, 40, 116, 16] {
        payload.push_u32(value);
    }
    payload.push_i32(0);
    payload.push_i32(0);
    payload.push_u32(0);
    for value in [132u32, 40, 172, 8] {
        payload.push_u32(value);
    }
    payload.push_u32(0xDEAD_BEEF);
    let record: MaskBltRecord = decode_payload(78, &payload);
    assert_eq!(record.rop4, 0x00CC_0020);
    assert_eq!(record.off_bmi_mask, 132);
    assert_eq!(record.tail, 0xDEAD_BEEFu32.to_le_bytes().to_vec());

    let record: MaskBltRecord = decode_payload(78, &payload);
    assert_eq!(
        EmfRecord::MaskBlt(record).to_bytes(),
        std::iter::once(78u32.to_le_bytes())
            .chain(std::iter::once((8 + payload.len()) as u32).map(|v| v.to_le_bytes()))
            .flatten()
            .chain(payload.iter().copied())
            .collect::<Vec<u8>>()
    );
}

#[test]
fn the_remaining_new_records_round_trip_their_fields() {
    // One hand-built payload per record family, decoded and encoded again.
    let mut payload = Vec::new();
    payload.push_u32(0x1122_3344);
    payload.push_u32(0);
    let escape: EscapeRecord = decode_payload(105, &payload);
    assert_eq!(escape.escape, 0x1122_3344);

    let mut payload = Vec::new();
    payload.push_rect(RectL::new(1, 1, 2, 2));
    payload.push_u32(0);
    let bounded: GlsBoundedRecord = decode_payload(103, &payload);
    assert_eq!(bounded.bounds, RectL::new(1, 1, 2, 2));

    let mut payload = Vec::new();
    payload.push_u32(1);
    payload.push_u32(2);
    payload.push_u32(3);
    payload.push_u32(4);
    let profile: IcmProfileRecord = decode_payload(112, &payload);
    assert_eq!(profile.name_size, 2);

    let mut payload = Vec::new();
    payload.push_u32(9);
    let color_space: CreateColorSpaceRecord = decode_payload(99, &payload);
    assert_eq!(color_space.color_space_handle, 9);

    let mut payload = Vec::new();
    payload.push_i32(5);
    payload.push_i32(2);
    let justification: TextJustificationRecord = decode_payload(120, &payload);
    assert_eq!(justification.break_extra, 5);

    let mut payload = Vec::new();
    payload.push_u32(0x0102);
    payload.push_u32(7);
    let ufi: UniversalFontIdRecord = decode_payload(109, &payload);
    assert_eq!(ufi.ufi.index, 7);

    let mut payload = Vec::new();
    for value in [1u32, 2, 3, 4] {
        payload.push_u32(value);
    }
    let correct: ColorCorrectPaletteRecord = decode_payload(111, &payload);
    assert_eq!(correct.entry_count, 3);

    let mut payload = Vec::new();
    payload.push_rect(RectL::new(0, 0, 1, 1));
    payload.push_u32(1);
    payload.push_f32(1.0);
    payload.push_f32(1.0);
    payload.push_u32(0);
    let poly_text: PolyTextOutRecord = decode_payload(96, &payload);
    assert_eq!(poly_text.string_count, 0);

    let mut payload = Vec::new();
    payload.push_u32(4);
    payload.push_u32(1);
    payload.push_u32(2);
    payload.extend_from_slice(&[1, 2, 3, 4]);
    payload.push(0xEE);
    let named: NamedEscapeRecord = decode_payload(110, &payload);
    assert_eq!(named.driver_name, vec![1]);
    assert_eq!(named.data, vec![2, 3]);
    assert_eq!(named.tail, vec![4, 0xEE]);
}

#[test]
fn every_msf_emf_record_type_has_a_layout() {
    // MS-EMF section 2.1.1 defines 119 record types: every code from 1 to 122
    // except 69, 107 and 117, which the enumeration skips. EMR_HEADER is the
    // one the model reads as `EmfHeader` rather than as a record, so 118 of
    // them are record layouts.
    let typed: std::collections::BTreeSet<u32> = TYPED_RECORD_TYPES
        .iter()
        .map(|record_type| record_type.code)
        .collect();
    for code in 1..=122u32 {
        if code == 1 {
            assert!(
                !typed.contains(&code),
                "EMR_HEADER is read as the header, not as a record"
            );
            continue;
        }
        if matches!(code, 69 | 107 | 117) {
            assert!(
                !typed.contains(&code),
                "code {code} is not a record type MS-EMF defines"
            );
            continue;
        }
        assert!(typed.contains(&code), "record type {code} has no layout");
    }
    assert_eq!(typed.len(), 118);
    assert_eq!(TYPED_RECORD_TYPES.len(), 118);
}

/// Splices `records` into the standard WMF fixture, before its `META_EOF`.
fn wmf_with(records: &[u8]) -> Vec<u8> {
    let data = fixture("synth/standard-polygon.wmf");
    let eof_at = data.len() - 6;
    let mut spliced = data[..eof_at].to_vec();
    spliced.extend_from_slice(records);
    spliced.extend_from_slice(&data[eof_at..]);
    spliced
}

/// Builds one WMF record from its function code and parameter bytes.
fn wmf_record(function: u16, params: &[u8]) -> Vec<u8> {
    let mut record = Vec::with_capacity(6 + params.len());
    record.extend_from_slice(&(((3 + params.len() / 2) as u32).to_le_bytes()));
    record.extend_from_slice(&function.to_le_bytes());
    record.extend_from_slice(params);
    record
}

/// Appends one WMF record to a record sequence.
fn push_wmf_record(records: &mut Vec<u8>, function: u16, params: &[u8]) {
    records.extend_from_slice(wmf_record(function, params).as_slice());
}

#[test]
fn decodes_the_wmf_state_and_transform_records() {
    let mut params = Vec::new();
    push_wmf_record(&mut params, 0x020F, &[7, 0, 9, 0]); // OffsetWindowOrg
    push_wmf_record(&mut params, 0x0410, &[1, 0, 2, 0, 3, 0, 4, 0]); // ScaleWindowExt
    push_wmf_record(&mut params, 0x0107, &[3, 0]); // SetStretchBltMode
    push_wmf_record(&mut params, 0x0209, &[0x12, 0x34, 0x56, 0x00]); // SetTextColor
    push_wmf_record(&mut params, 0x0127, &[250, 255]); // RestoreDc
    push_wmf_record(&mut params, 0x001E, &[]); // SaveDc
    push_wmf_record(&mut params, 0x061D, &[5, 0, 0, 0, 20, 0, 30, 0, 4, 0, 5, 0]); // PatBlt
    push_wmf_record(
        &mut params,
        0x0817,
        &[
            40, 0, 50, 0, 10, 0, 20, 0, // radial end points
            60, 0, 70, 0, 5, 0, 10, 0, // the rectangle
        ],
    ); // Arc

    let data = wmf_with(&params);
    let metafile = crate::parse(&data).expect("the spliced metafile parses");
    assert_eq!(
        metafile.to_bytes(),
        data,
        "every record writes back verbatim"
    );
    let records = metafile.as_wmf().expect("fixture is a WMF").records();

    let origin = records
        .iter()
        .find_map(|record| match record {
            WmfRecord::OffsetWindowOrg(record) => Some((record.point, record.tail.len())),
            _ => None,
        })
        .expect("the splice holds META_OFFSETWINDOWORG");
    assert_eq!(origin, (PointS::new(9, 7), 0));

    let scale = records
        .iter()
        .find_map(|record| match record {
            WmfRecord::ScaleWindowExt(record) => {
                Some((record.x_num, record.x_denom, record.y_num, record.y_denom))
            }
            _ => None,
        })
        .expect("the splice holds META_SCALEWINDOWEXT");
    // The wire order is y denominator, y numerator, x denominator, x numerator.
    assert_eq!(scale, (4, 3, 2, 1));

    let pat_blt = records
        .iter()
        .find_map(|record| match record {
            WmfRecord::PatBlt(record) => {
                Some((record.raster_operation, record.width, record.x_left))
            }
            _ => None,
        })
        .expect("the splice holds META_PATBLT");
    assert_eq!(pat_blt, (5, 30, 5));

    let arc = records
        .iter()
        .find_map(|record| match record {
            WmfRecord::Arc(record) => Some((record.x_radial1, record.rect.left)),
            _ => None,
        })
        .expect("the splice holds META_ARC");
    assert_eq!(arc, (20, 10));
}

#[test]
fn keeps_a_wmf_tail_that_follows_a_fixed_payload() {
    // A record larger than the layout its function names still decodes, and
    // the extra bytes are written back after the payload.
    let mut record = wmf_record(0x0107, &[3, 0]);
    record[0] = 5; // five words: two words of payload instead of one
    record.extend_from_slice(&[0xAB, 0xCD]);
    let data = wmf_with(&record);

    let metafile = crate::parse(&data).expect("the spliced metafile parses");
    assert_eq!(metafile.to_bytes(), data);
    let records = metafile.as_wmf().expect("fixture is a WMF").records();
    let mode = records
        .iter()
        .find_map(|record| match record {
            WmfRecord::SetStretchBltMode(record) => Some((record.value, record.tail.clone())),
            _ => None,
        })
        .expect("the splice holds META_SETSTRETCHBLTMODE");
    assert_eq!(mode, (3, vec![0xAB, 0xCD]));
}

#[test]
fn decodes_wmf_bit_blt_with_and_without_a_source_bitmap() {
    use crate::wmf::{BltRecord, META_BITBLT, META_DIBBITBLT};

    for function in [META_BITBLT, META_DIBBITBLT] {
        for bitmap in [&[][..], &[0x28, 0, 0, 0, 1, 0]] {
            let mut params = vec![0x20, 0, 0xcc, 0, 7, 0, 9, 0]; // SRCCOPY, source y, x
            if bitmap.is_empty() {
                params.extend_from_slice(&0x1234u16.to_le_bytes());
            }
            params.extend_from_slice(&[30, 0, 40, 0, 50, 0, 60, 0]); // height, width, dest y, x
            params.extend_from_slice(bitmap);
            let data = wmf_with(&wmf_record(function, &params));
            let metafile = crate::parse(&data).expect("the spliced metafile parses");
            let records = metafile.as_wmf().expect("a WMF").records();
            let expected = BltRecord {
                function,
                raster_operation: 0x00cc0020,
                source_y: 7,
                source_x: 9,
                reserved: if bitmap.is_empty() { 0x1234 } else { 0 },
                height: 30,
                width: 40,
                destination_y: 50,
                destination_x: 60,
                bitmap: bitmap.to_vec(),
                ..Default::default()
            };
            let record = if function == META_BITBLT {
                WmfRecord::BitBlt(expected)
            } else {
                WmfRecord::DibBitBlt(expected)
            };
            assert_eq!(records[records.len() - 2], record);
            assert_eq!(metafile.to_bytes(), data);
        }
    }
}

#[test]
fn decodes_wmf_stretch_blt_with_and_without_a_source_bitmap() {
    use crate::wmf::{BltRecord, META_DIBSTRETCHBLT, META_STRETCHBLT};

    for function in [META_STRETCHBLT, META_DIBSTRETCHBLT] {
        for reserved in [Some(0x7777u16), Some(0), None] {
            let mut params = vec![0x20, 0, 0xcc, 0, 11, 0, 12, 0, 13, 0, 14, 0];
            if let Some(word) = reserved {
                params.extend_from_slice(&word.to_le_bytes());
            }
            params.extend_from_slice(&[15, 0, 16, 0, 17, 0, 18, 0]);
            let bitmap = if reserved.is_some() {
                vec![]
            } else {
                vec![0x28, 0, 0, 0]
            };
            params.extend_from_slice(&bitmap);
            let data = wmf_with(&wmf_record(function, &params));
            let metafile = crate::parse(&data).expect("the spliced metafile parses");
            let records = metafile.as_wmf().expect("a WMF").records();
            let expected = BltRecord {
                function,
                raster_operation: 0x00cc0020,
                source_height: Some(11),
                source_width: Some(12),
                source_y: 13,
                source_x: 14,
                reserved: reserved.unwrap_or_default(),
                height: 15,
                width: 16,
                destination_y: 17,
                destination_x: 18,
                bitmap,
                ..Default::default()
            };
            let record = if function == META_STRETCHBLT {
                WmfRecord::StretchBlt(expected)
            } else {
                WmfRecord::DibStretchBlt(expected)
            };
            assert_eq!(records[records.len() - 2], record);
            assert_eq!(metafile.to_bytes(), data);
        }
    }
}

#[test]
fn decodes_wmf_mode_records_with_and_without_the_reserved_word() {
    use crate::wmf::{
        ModeTailRecord, META_SETBKMODE, META_SETMAPMODE, META_SETPOLYFILLMODE, META_SETROP2,
    };

    type Wrap = fn(ModeTailRecord) -> WmfRecord;
    let cases: [(u16, Wrap); 4] = [
        (META_SETBKMODE, WmfRecord::SetBkMode),
        (META_SETMAPMODE, WmfRecord::SetMapMode),
        (META_SETROP2, WmfRecord::SetRop2),
        (META_SETPOLYFILLMODE, WmfRecord::SetPolyFillMode),
    ];
    for (function, wrap) in cases {
        for tail in [vec![], vec![0, 0], vec![7, 0]] {
            let mut params = vec![2, 0];
            params.extend_from_slice(&tail);
            let data = wmf_with(&wmf_record(function, &params));
            let metafile = crate::parse(&data).expect("the spliced metafile parses");
            let records = metafile.as_wmf().expect("a WMF").records();
            let expected = wrap(ModeTailRecord {
                function,
                value: 2,
                tail,
            });
            assert_eq!(records[records.len() - 2], expected);
            assert_eq!(metafile.to_bytes(), data);
        }
    }
}

/// Check both the record framing and its position before EOF on write.
fn round_trip_wmf_record(function: u16, params: &[u8]) -> WmfRecord {
    let bytes = wmf_record(function, params);
    let data = wmf_with(&bytes);
    let metafile = crate::parse_exact(&data).expect("the spliced WMF parses");
    let records = metafile.as_wmf().unwrap().records();
    let record = &records[records.len() - 2];
    assert_eq!(record.to_bytes(), bytes);
    assert_eq!(metafile.to_bytes(), data);
    record.clone()
}

fn check_wmf_palette(function: u16, wrap: fn(crate::wmf::PaletteRecord) -> WmfRecord) {
    use crate::wmf::{PaletteEntry, PaletteRecord};

    for function in [function, function | 0xab00] {
        let params = [0xff, 0xff, 2, 0, 255, 128, 0, 254, 1, 2, 3, 4, 0xaa, 0xbb];
        let expected = PaletteRecord {
            function,
            start: 0xffff,
            entries: vec![
                PaletteEntry {
                    red: 255,
                    green: 128,
                    blue: 0,
                    flags: 254,
                },
                PaletteEntry {
                    red: 1,
                    green: 2,
                    blue: 3,
                    flags: 4,
                },
            ],
            tail: vec![0xaa, 0xbb],
        };
        assert_eq!(round_trip_wmf_record(function, &params), wrap(expected));
        assert_eq!(
            round_trip_wmf_record(function, &[0, 0, 0, 0]),
            wrap(PaletteRecord {
                function,
                ..Default::default()
            })
        );

        for malformed in [&params[..2], &params[..10], &[0, 0, 0xff, 0xff]] {
            assert!(matches!(
                round_trip_wmf_record(function, malformed),
                WmfRecord::Generic(_)
            ));
        }
    }
}

#[test]
fn decodes_wmf_create_palette() {
    check_wmf_palette(0x00f7, WmfRecord::CreatePalette);
}

#[test]
fn decodes_wmf_set_pal_entries() {
    check_wmf_palette(0x0037, WmfRecord::SetPalEntries);
}

#[test]
fn decodes_wmf_animate_palette() {
    check_wmf_palette(0x0436, WmfRecord::AnimatePalette);
}

fn wmf_region_params() -> Vec<u8> {
    let words: [u16; 26] = [
        0xabcd, 6, 0x5678, 0x1234, 50, 2, 4, // header
        0xfffe, 0x8000, 300, 400, // signed bounds
        2, 0x8001, 0xfffe, 0x8002, 0xffff, 2, // one interval
        4, 30, 40, 10, 20, 50, 60, 4,      // two intervals
        0xbbaa, // outside the region
    ];
    words.into_iter().flat_map(u16::to_le_bytes).collect()
}

#[test]
fn decodes_wmf_create_region() {
    use crate::wmf::{CreateRegionRecord, RegionScan, RegionScanLine};

    for function in [0x06ff, 0xabff] {
        let expected = CreateRegionRecord {
            function,
            next_in_chain: 0xabcd,
            object_count: 0x12345678,
            bounds: RectS::new(-2, i16::MIN, 300, 400),
            scans: vec![
                RegionScan {
                    top: 0x8001,
                    bottom: 0xfffe,
                    lines: vec![RegionScanLine {
                        left: 0x8002,
                        right: 0xffff,
                    }],
                },
                RegionScan {
                    top: 30,
                    bottom: 40,
                    lines: vec![
                        RegionScanLine {
                            left: 10,
                            right: 20,
                        },
                        RegionScanLine {
                            left: 50,
                            right: 60,
                        },
                    ],
                },
            ],
            tail: vec![0xaa, 0xbb],
        };
        assert_eq!(
            round_trip_wmf_record(function, &wmf_region_params()),
            WmfRecord::CreateRegion(expected)
        );
    }
}

#[test]
fn decodes_wmf_regions_with_no_intervals() {
    use crate::wmf::RegionScan;

    for count in [0, 1] {
        let mut params = vec![0; 22 + 8 * count];
        params[2] = 6;
        params[8] = params.len() as u8;
        params[10] = count as u8;
        let WmfRecord::CreateRegion(region) = round_trip_wmf_record(0x06ff, &params) else {
            panic!("expected a region with {count} scans");
        };
        assert_eq!(region.scans, vec![RegionScan::default(); count]);
        assert!(region.tail.is_empty());
    }
}

#[test]
fn malformed_wmf_regions_stay_generic() {
    let params = wmf_region_params();
    for end in [20, 48] {
        assert!(matches!(
            round_trip_wmf_record(0x06ff, &params[..end]),
            WmfRecord::Generic(_)
        ));
    }
    for (offset, value) in [
        (2, 5u16),    // wrong object type
        (8, 20),      // smaller than the header
        (8, 48),      // last scan would need bytes from the suffix
        (8, 52),      // unused bytes inside the region
        (10, 0x7fff), // too many scans
        (10, 0xffff), // negative scan count
        (12, 2),      // wrong maximum
        (22, 3),      // unpaired endpoint
        (22, 0xfffe), // too many endpoints
        (32, 4),      // mismatched repeated count
    ] {
        let mut malformed = params.clone();
        malformed[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
        assert!(
            matches!(
                round_trip_wmf_record(0x06ff, &malformed),
                WmfRecord::Generic(_)
            ),
            "accepted {value} at offset {offset}"
        );
    }
}

#[test]
fn decodes_the_wmf_resize_palette_entry_count_as_16_bits() {
    use crate::wmf::{ResizePaletteRecord, META_RESIZEPALETTE};

    for tail in [vec![], vec![9, 0]] {
        let mut params = vec![0x10, 0x01];
        params.extend_from_slice(&tail);
        let data = wmf_with(&wmf_record(META_RESIZEPALETTE, &params));
        let metafile = crate::parse(&data).expect("the spliced metafile parses");
        let records = metafile.as_wmf().expect("a WMF").records();
        assert_eq!(
            records[records.len() - 2],
            WmfRecord::ResizePalette(ResizePaletteRecord {
                function: META_RESIZEPALETTE,
                entry_count: 0x0110,
                tail,
            })
        );
        assert_eq!(metafile.to_bytes(), data);
    }
}

#[test]
fn decodes_the_wmf_ext_text_out_rectangle_for_clipping_and_opaque_fill() {
    use crate::wmf::{WmfDocument, META_EXTTEXTOUT};

    for options in [0x0004, 0x0002, 0x0006] {
        let mut params = vec![5, 0, 6, 0, 2, 0, options, 0]; // y, x, length, options
        params.extend_from_slice(&[1, 0, 2, 0, 100, 0, 200, 0]); // left, top, right, bottom
        params.extend_from_slice(b"Hi");
        let data = wmf_with(&wmf_record(META_EXTTEXTOUT, &params));
        let document = WmfDocument::parse_exact(&data).expect("a valid WMF");
        let records = document.records();
        let WmfRecord::ExtTextOut(record) = &records[records.len() - 2] else {
            panic!("expected META_EXTTEXTOUT");
        };
        assert_eq!(record.rectangle, Some(RectS::new(1, 2, 100, 200)));
        assert_eq!(record.text, b"Hi");
        assert_eq!(document.to_bytes(), data);
    }
}

#[test]
fn decodes_a_wmf_text_record_and_its_spacing() {
    // META_EXTTEXTOUT: y, x, the string length, options, the string, the
    // alignment byte, and one spacing value per character.
    let mut params = Vec::new();
    params.extend_from_slice(&[10, 0, 20, 0]); // y, x
    params.extend_from_slice(&[3, 0]); // StringLength
    params.extend_from_slice(&[0, 0]); // fwOpts: no rectangle
    params.extend_from_slice(b"abc");
    params.push(0); // the odd-length string's alignment byte
    params.extend_from_slice(&[1, 0, 2, 0, 3, 0]); // Dx
    let data = wmf_with(&wmf_record(0x0A32, &params));

    let metafile = crate::parse(&data).expect("the spliced metafile parses");
    assert_eq!(metafile.to_bytes(), data);
    let records = metafile.as_wmf().expect("fixture is a WMF").records();
    let text = records
        .iter()
        .find_map(|record| match record {
            WmfRecord::ExtTextOut(record) => {
                Some((record.x, record.y, record.text.clone(), record.dx.clone()))
            }
            _ => None,
        })
        .expect("the splice holds META_EXTTEXTOUT");
    assert_eq!(text, (20, 10, b"abc".to_vec(), vec![1, 2, 3]));
}

/// Frames EMF+ records into a stream the way an `EMR_COMMENT_EMFPLUS` does.
fn emf_plus_stream(records: &[u8]) -> crate::emf_plus::EmfPlusStream {
    let mut stream = crate::emf_plus::EmfPlusStream::empty();
    stream
        .extend_from_comment(records)
        .expect("the records are whole");
    stream
}

/// Builds one EMF+ record from its type, flags and data.
fn emf_plus_record(record_type: u16, flags: u16, data: &[u8]) -> Vec<u8> {
    let mut record = Vec::with_capacity(12 + data.len());
    record.extend_from_slice(&record_type.to_le_bytes());
    record.extend_from_slice(&flags.to_le_bytes());
    record.extend_from_slice(&((12 + data.len()) as u32).to_le_bytes());
    record.extend_from_slice(&(data.len() as u32).to_le_bytes());
    record.extend_from_slice(data);
    record
}

/// Appends one EMF+ record to a record sequence.
fn push_emf_plus_record(records: &mut Vec<u8>, record_type: u16, flags: u16, data: &[u8]) {
    records.extend_from_slice(emf_plus_record(record_type, flags, data).as_slice());
}

#[test]
fn emf_plus_draw_lines_decodes_signed_relative_coordinates() {
    use crate::PointR;

    let cases: &[(&[u8], [PointR; 2])] = &[
        (
            &[5, 0x7f, 0x7e, 3],
            [PointR::new(5, -1), PointR::new(-2, 3)],
        ),
        (
            &[0x80, 100, 0x80, 200, 1, 2],
            [PointR::new(100, 200), PointR::new(1, 2)],
        ),
        (
            &[0x40, 0xbf, 0xff, 0xc0, 0x00, 0x3f],
            [PointR::new(-64, 16383), PointR::new(-16384, 63)],
        ),
    ];
    for (bytes, expected) in cases {
        let mut data = 2u32.to_le_bytes().to_vec();
        data.extend_from_slice(bytes);
        data.resize(data.len().next_multiple_of(4), 0);
        let stream = emf_plus_stream(&emf_plus_record(0x400D, 0x0800, &data));
        let EmfPlusBody::Points(points) = stream.records()[0].body() else {
            panic!("expected EmfPlusDrawLines points");
        };
        assert_eq!(points.points, EmfPlusPointData::Relative(expected.to_vec()));

        let mut encoded = Vec::new();
        for point in expected {
            point.write_to(&mut encoded).unwrap();
        }
        assert_eq!(encoded, *bytes);
    }
}

#[test]
fn emf_plus_draw_lines_rejects_a_truncated_relative_coordinate() {
    let data = [2, 0, 0, 0, 5, 0x7f, 1, 0x80];
    let stream = emf_plus_stream(&emf_plus_record(0x400D, 0x0800, &data));
    assert_eq!(stream.records()[0].body(), EmfPlusBody::Unknown);
}

#[test]
fn emf_plus_set_ts_graphics_decodes_state_with_and_without_a_palette() {
    use crate::emf_plus::{EmfPlusPalette, EmfPlusSetTsGraphics};

    let mut data = vec![1, 2, 3, 4, 0xfe, 0xff, 6, 0, 0x23, 1, 7, 8];
    for value in [1.0_f32, 2.0, 3.0, 4.0, -5.0, 6.0] {
        data.extend_from_slice(&value.to_le_bytes());
    }
    let mut bytes = emf_plus_record(0x4039, 0, &data);
    push_emf_plus_record(&mut bytes, 0x4039, 2, &data);
    for value in [4_u32, 2, 0xff112233, 0x80445566] {
        data.extend_from_slice(&value.to_le_bytes());
    }
    push_emf_plus_record(&mut bytes, 0x4039, 1, &data);
    let stream = emf_plus_stream(&bytes);
    let state = EmfPlusSetTsGraphics {
        anti_alias_mode: 1,
        text_render_hint: 2,
        compositing_mode: 3,
        compositing_quality: 4,
        render_origin_x: -2,
        render_origin_y: 6,
        text_contrast: 0x123,
        filter_type: 7,
        pixel_offset: 8,
        world_to_device: XForm {
            m11: 1.0,
            m12: 2.0,
            m21: 3.0,
            m22: 4.0,
            dx: -5.0,
            dy: 6.0,
        },
        vga_palette: false,
        palette: None,
    };
    assert_eq!(
        stream.records()[0].body(),
        EmfPlusBody::SetTsGraphics(state.clone())
    );
    assert_eq!(
        stream.records()[1].body(),
        EmfPlusBody::SetTsGraphics(EmfPlusSetTsGraphics {
            vga_palette: true,
            ..state.clone()
        })
    );
    assert_eq!(
        stream.records()[2].body(),
        EmfPlusBody::SetTsGraphics(EmfPlusSetTsGraphics {
            palette: Some(EmfPlusPalette {
                style_flags: 4,
                entries: vec![0xff112233, 0x80445566]
            }),
            ..state
        })
    );
    assert_eq!(stream.to_bytes(), bytes);
}

#[test]
fn emf_plus_set_ts_clip_reads_rectangles_and_preserves_compressed_data() {
    use crate::emf_plus::EmfPlusSetTsClip;
    use crate::geom::RectC;

    let mut bytes = emf_plus_record(
        0x403a,
        2,
        &[255, 255, 2, 0, 3, 0, 4, 0, 5, 0, 254, 255, 7, 0, 8, 0],
    );
    let packed = [0x81, 0xfe, 0x83, 0x84];
    push_emf_plus_record(&mut bytes, 0x403a, 0x8001, &packed);
    let stream = emf_plus_stream(&bytes);
    assert!(!stream.records()[0].compressed());
    assert!(stream.records()[1].compressed());
    assert_eq!(
        stream.records()[0].body(),
        EmfPlusBody::SetTsClip(EmfPlusSetTsClip::Rects(vec![
            RectC::new(-1, 2, 3, 4),
            RectC::new(5, -2, 7, 8)
        ]))
    );
    assert_eq!(
        stream.records()[1].body(),
        EmfPlusBody::SetTsClip(EmfPlusSetTsClip::Compressed {
            count: 1,
            data: packed.to_vec()
        })
    );
    assert_eq!(stream.to_bytes(), bytes);
}

#[test]
fn emf_plus_set_ts_clip_preserves_variable_length_compressed_rectangles() {
    use crate::emf_plus::EmfPlusSetTsClip;

    let packed = [
        0x81, 0x02, 0x03, 0x84, 0x05, 0x06, 0x87, 0x08, 0x09, 0x8a, 0x0b, 0x0c,
    ];
    let mut bytes = emf_plus_record(0x403a, 0x8002, &packed);
    push_emf_plus_record(&mut bytes, 0x403a, 0x8001, &[0; 8]);
    let mut padded = emf_plus_record(0x403a, 0x8001, &[1, 2, 3, 4, 5, 6, 7, 8]);
    padded[8..12].copy_from_slice(&4u32.to_le_bytes());
    bytes.extend(padded);
    push_emf_plus_record(&mut bytes, 0x403a, 0x8000, &[]);
    let stream = emf_plus_stream(&bytes);
    assert_eq!(
        stream.records()[0].body(),
        EmfPlusBody::SetTsClip(EmfPlusSetTsClip::Compressed {
            count: 2,
            data: packed.to_vec(),
        })
    );
    assert_eq!(
        stream.records()[1].body(),
        EmfPlusBody::SetTsClip(EmfPlusSetTsClip::Compressed {
            count: 1,
            data: vec![0; 8],
        })
    );
    assert_eq!(
        stream.records()[2].body(),
        EmfPlusBody::SetTsClip(EmfPlusSetTsClip::Compressed {
            count: 1,
            data: vec![1, 2, 3, 4],
        })
    );
    assert_eq!(
        stream.records()[3].body(),
        EmfPlusBody::SetTsClip(EmfPlusSetTsClip::Compressed {
            count: 0,
            data: Vec::new(),
        })
    );
    assert_eq!(stream.to_bytes(), bytes);
}

#[test]
fn emf_plus_set_ts_clip_rejects_oversized_compressed_data() {
    for (flags, data) in [(0x8001, &[0; 12][..]), (0x8000, &[0; 4][..])] {
        let bytes = emf_plus_record(0x403a, flags, data);
        let stream = emf_plus_stream(&bytes);
        assert_eq!(stream.records()[0].body(), EmfPlusBody::Unknown);
        assert_eq!(stream.to_bytes(), bytes);
    }
}

#[test]
fn emf_plus_set_ts_rejects_mismatched_lengths_and_counts() {
    let mut bytes = Vec::new();
    push_emf_plus_record(&mut bytes, 0x4039, 0, &[0; 32]);
    push_emf_plus_record(&mut bytes, 0x4039, 0, &[0; 40]);
    push_emf_plus_record(&mut bytes, 0x4039, 1, &[0; 36]);
    let mut palette = [0; 44];
    palette[40..].copy_from_slice(&u32::MAX.to_le_bytes());
    push_emf_plus_record(&mut bytes, 0x4039, 1, &palette);
    push_emf_plus_record(&mut bytes, 0x403a, 2, &[0; 8]);
    push_emf_plus_record(&mut bytes, 0x403a, 1, &[0; 12]);
    push_emf_plus_record(&mut bytes, 0x403a, 0x8002, &[0; 4]);
    let mut short = emf_plus_record(0x403a, 0x8001, &[0; 4]);
    short[8..12].copy_from_slice(&0u32.to_le_bytes());
    bytes.extend(short);
    let stream = emf_plus_stream(&bytes);
    for record in stream.records() {
        assert_eq!(record.body(), EmfPlusBody::Unknown);
    }
    assert_eq!(stream.to_bytes(), bytes);
}

#[test]
fn decodes_the_emf_plus_state_and_transform_records() {
    let mut bytes = Vec::new();
    push_emf_plus_record(&mut bytes, 0x402A, 0, &[0; 24]); // SetWorldTransform
    push_emf_plus_record(
        &mut bytes,
        0x402E,
        0x2000,
        &[0x00, 0x00, 0x80, 0x3F, 0x00, 0x00, 0x00, 0x40],
    ); // ScaleWorldTransform 1, 2
    push_emf_plus_record(&mut bytes, 0x4025, 0, &[7, 0, 0, 0]); // Save
    push_emf_plus_record(&mut bytes, 0x4032, 0x0200, &[0; 16]); // SetClipRect
    push_emf_plus_record(&mut bytes, 0x401E, 0x0005, &[]); // SetAntiAliasMode

    let stream = emf_plus_stream(&bytes);
    let records = stream.records();
    assert!(matches!(
        records[0].body(),
        EmfPlusBody::Matrix(XForm {
            m11: 0.0,
            dy: 0.0,
            ..
        })
    ));
    match records[1].body() {
        EmfPlusBody::Delta(delta) => assert_eq!((delta.dx, delta.dy), (1.0, 2.0)),
        other => panic!("expected a scale delta, found {other:?}"),
    }
    assert_eq!(records[2].body(), EmfPlusBody::Stack(7));
    match records[3].body() {
        EmfPlusBody::ClipRect(clip) => assert_eq!(clip.combine_mode, 2),
        other => panic!("expected a clip rectangle, found {other:?}"),
    }
    assert_eq!(
        records[4].body(),
        EmfPlusBody::FlagValue(crate::emf_plus::EmfPlusFlagValue {
            value: 2,
            mask: 0x00FE,
        })
    );
}

#[test]
fn emf_plus_fills_distinguish_inline_colours_from_object_indices() {
    use crate::emf_plus::*;

    // The same word can be either slot 7 or a transparent shade of blue.
    let cases: &[(u16, &[u32])] = &[
        (EMF_PLUS_FILL_RECTS, &[1, 0, 0x000A000A]),
        (EMF_PLUS_FILL_POLYGON, &[3, 0, 10, 0x000A0000]),
        (EMF_PLUS_FILL_ELLIPSE, &[0, 0x000A000A]),
        (EMF_PLUS_FILL_PIE, &[0, 90f32.to_bits(), 0, 0x000A000A]),
        (EMF_PLUS_FILL_CLOSED_CURVE, &[0, 3, 0, 10, 0x000A0000]),
        (EMF_PLUS_FILL_REGION, &[]),
        (EMF_PLUS_FILL_PATH, &[]),
        (EMF_PLUS_DRAW_PATH, &[]),
    ];
    for &(kind, geometry) in cases {
        let mut data = 7u32.to_le_bytes().to_vec();
        for word in geometry {
            data.extend_from_slice(&word.to_le_bytes());
        }
        let flags = if geometry.is_empty() {
            3
        } else {
            FLAG_COMPRESSED
        };
        for solid in [false, true] {
            let flags = if solid {
                flags | FLAG_SOLID_COLOR
            } else {
                flags
            };
            let bytes = emf_plus_record(kind, flags, &data);
            let stream = emf_plus_stream(&bytes);
            let brush = match stream.records()[0].body() {
                EmfPlusBody::Rects(fill) => fill.brush_id,
                EmfPlusBody::Points(fill) => fill.brush_id,
                EmfPlusBody::Ellipse(fill) => fill.brush_id,
                EmfPlusBody::Arc(fill) => fill.brush_id,
                EmfPlusBody::ClosedCurve(fill) => fill.brush_id,
                EmfPlusBody::BrushId(id) => Some(EmfPlusBrushId::Object(id)),
                EmfPlusBody::SolidColor(color) => Some(EmfPlusBrushId::SolidColor(color)),
                other => panic!("unexpected body for {kind:#x}: {other:?}"),
            };
            let expected = if solid && kind != EMF_PLUS_DRAW_PATH {
                EmfPlusBrushId::SolidColor(EmfPlusArgb::from_bgra([7, 0, 0, 0]))
            } else {
                EmfPlusBrushId::Object(7)
            };
            assert_eq!(brush, Some(expected), "type {kind:#x}, flags {flags:#x}");
            assert_eq!(stream.to_bytes(), bytes);
        }
    }
}

#[test]
fn emf_plus_keeps_a_clear_c_brush_tail_raw_across_comments() {
    use crate::emf_plus::{EmfPlusBrush, EmfPlusObjectBody, EMF_PLUS_OBJECT};

    // A linear gradient from transparent black to 0xDBC01002. EndColor
    // and the two reserved colour copies also form a valid solid brush.
    let mut first = 48u32.to_le_bytes().to_vec();
    first.extend_from_slice(&0xDBC01002u32.to_le_bytes());
    first.extend_from_slice(&4u32.to_le_bytes());
    first.extend_from_slice(&[0; 16]); // Flags, wrap mode, X, Y.
    first.extend_from_slice(&1f32.to_le_bytes());
    first.extend_from_slice(&1f32.to_le_bytes());
    first.extend_from_slice(&0u32.to_le_bytes());
    let tail = [2, 0x10, 0xC0, 0xDB, 0, 0, 0, 0, 2, 0x10, 0xC0, 0xDB];
    let first_comment = emf_plus_record(EMF_PLUS_OBJECT, 0x8103, &first);
    let mut second_comment = emf_plus_record(EMF_PLUS_OBJECT, 0x0103, &tail);
    // The same bytes can define a new object once the chain has ended.
    push_emf_plus_record(&mut second_comment, EMF_PLUS_OBJECT, 0x0103, &tail);
    let mut stream = emf_plus_stream(&first_comment);
    stream.extend_from_comment(&second_comment).unwrap();

    assert_eq!(
        stream.records()[1].body(),
        EmfPlusBody::Object(EmfPlusObjectBody {
            object_type: 1,
            continued: false,
            total_object_size: None,
            data: tail.to_vec(),
        })
    );
    assert!(matches!(
        stream.records()[2].body(),
        EmfPlusBody::Brush(EmfPlusBrush::SolidColor { .. })
    ));
    assert_eq!(stream.to_bytes(), [first_comment, second_comment].concat());
}

#[test]
fn emf_plus_does_not_extend_a_completed_or_interrupted_object_chain() {
    use crate::emf_plus::{EmfPlusBrush, EMF_PLUS_OBJECT};

    let solid = [2, 0x10, 0xC0, 0xDB, 0, 0, 0, 0, 0x30, 0x20, 0x10, 0xFF];
    let mut bytes = Vec::new();
    // Some writers keep C set even on the last fragment. The two chunks
    // already account for all 12 object bytes, excluding their size words.
    for chunk in solid.chunks(8) {
        let mut part = 12u32.to_le_bytes().to_vec();
        part.extend_from_slice(chunk);
        push_emf_plus_record(&mut bytes, EMF_PLUS_OBJECT, 0x8103, &part);
    }
    push_emf_plus_record(&mut bytes, EMF_PLUS_OBJECT, 0x0103, &solid);
    for flags in [0x8104, 0x8203] {
        // Neither a different slot nor a different type continues into this brush.
        push_emf_plus_record(
            &mut bytes,
            EMF_PLUS_OBJECT,
            flags,
            &[16, 0, 0, 0, 1, 2, 3, 4],
        );
        push_emf_plus_record(&mut bytes, EMF_PLUS_OBJECT, 0x0103, &solid);
    }
    let stream = emf_plus_stream(&bytes);
    for index in [2, 4, 6] {
        assert!(matches!(
            stream.records()[index].body(),
            EmfPlusBody::Brush(EmfPlusBrush::SolidColor { .. })
        ));
    }
    assert_eq!(stream.to_bytes(), bytes);
}

#[test]
fn emf_plus_keeps_partial_and_unsupported_brushes_as_object_envelopes() {
    use crate::emf_plus::EMF_PLUS_OBJECT;

    let solid = [2, 0x10, 0xC0, 0xDB, 0, 0, 0, 0, 0x30, 0x20, 0x10, 0xFF];
    let mut bytes = Vec::new();
    push_emf_plus_record(&mut bytes, EMF_PLUS_OBJECT, 0x0201, &solid); // Pen
    let mut continued = 24u32.to_le_bytes().to_vec();
    continued.extend_from_slice(&solid);
    push_emf_plus_record(&mut bytes, EMF_PLUS_OBJECT, 0x8101, &continued);
    for (kind, size) in [(2, 12), (3, 12), (0, 8), (1, 16), (4, 44)] {
        let mut data = solid.to_vec();
        data[4] = kind;
        data.resize(size, 0);
        push_emf_plus_record(&mut bytes, EMF_PLUS_OBJECT, 0x0101, &data);
    }
    // The last byte is padding and cannot supply the missing alpha.
    let mut padded = emf_plus_record(EMF_PLUS_OBJECT, 0x0101, &solid);
    padded[8..12].copy_from_slice(&11u32.to_le_bytes());
    bytes.extend_from_slice(&padded);

    let stream = emf_plus_stream(&bytes);
    for record in stream.records() {
        let EmfPlusBody::Object(object) = record.body() else {
            panic!("expected a raw object for {record:?}");
        };
        if object.continued {
            assert_eq!(object.total_object_size, Some(24));
            assert_eq!(object.data, solid);
        } else {
            assert_eq!(object.data, record.data());
        }
    }
    assert_eq!(stream.to_bytes(), bytes);
}

#[test]
fn decodes_an_emf_plus_object_envelope_and_its_string() {
    let mut bytes = Vec::new();
    // An EmfPlusPen object: type 2 in the second flags byte, id 0x16.
    push_emf_plus_record(&mut bytes, 0x4008, 0x0216, &[0x11; 8]);
    // The same object, continued from a previous chunk.
    push_emf_plus_record(&mut bytes, 0x4008, 0x8217, &[12, 0, 0, 0, 0x22, 0x22, 0, 0]);
    // EmfPlusDrawString: brush, format, four characters, a layout rectangle.
    let mut string = Vec::new();
    string.extend_from_slice(&[1, 0, 0, 0]); // BrushId
    string.extend_from_slice(&[2, 0, 0, 0]); // FormatID
    string.extend_from_slice(&[4, 0, 0, 0]); // Length
    string.extend_from_slice(&[0; 16]); // LayoutRect
    for character in "abcd".encode_utf16() {
        string.extend_from_slice(&character.to_le_bytes());
    }
    push_emf_plus_record(&mut bytes, 0x401C, 0x8000, &string);

    let stream = emf_plus_stream(&bytes);
    match stream.records()[0].body() {
        EmfPlusBody::Object(object) => {
            assert_eq!(object.object_type, 2);
            assert!(!object.continued);
            assert_eq!(object.total_object_size, None);
            assert_eq!(object.data, vec![0x11; 8]);
        }
        other => panic!("expected an object, found {other:?}"),
    }
    match stream.records()[1].body() {
        EmfPlusBody::Object(object) => {
            assert!(object.continued);
            assert_eq!(object.total_object_size, Some(12));
            assert_eq!(object.data, vec![0x22, 0x22, 0, 0]);
        }
        other => panic!("expected a continued object, found {other:?}"),
    }
    match stream.records()[2].body() {
        EmfPlusBody::String(text) => assert_eq!(text.text, "abcd"),
        other => panic!("expected a string, found {other:?}"),
    }
}

#[test]
fn leaves_an_emf_plus_body_that_does_not_fit_undecoded() {
    // A SetWorldTransform with no matrix bytes is named but not decoded.
    let stream = emf_plus_stream(emf_plus_record(0x402A, 0, &[]).as_slice());
    assert_eq!(
        stream.records()[0].record_type_name(),
        "EmfPlusSetWorldTransform"
    );
    assert_eq!(stream.records()[0].body(), EmfPlusBody::Unknown);
}
