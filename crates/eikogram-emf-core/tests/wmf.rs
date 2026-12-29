use eikogram_emf_core::wmf::META_CREATEPATTERNBRUSH;
use eikogram_emf_core::WmfRecord;

fn pattern_brush_wmf(side: u16, pattern: &[u8], tail: &[u8]) -> Vec<u8> {
    let record_words = (38 + pattern.len() + tail.len()) as u32 / 2;
    let mut bytes = vec![1, 0, 9, 0, 0, 3]; // Standard WMF header, version 3.0.
    bytes.extend((9 + record_words + 3).to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(record_words.to_le_bytes());
    bytes.extend(0u16.to_le_bytes());

    bytes.extend(record_words.to_le_bytes());
    bytes.extend(META_CREATEPATTERNBRUSH.to_le_bytes());
    bytes.extend(2u16.to_le_bytes()); // BS_PATTERN
    bytes.extend(side.to_le_bytes());
    bytes.extend(side.to_le_bytes());
    bytes.extend((side.div_ceil(16) * 2).to_le_bytes());
    bytes.extend([1, 1]); // One plane, one bit per pixel.
    bytes.extend([0; 4]);
    bytes.extend([0; 18]);
    bytes.extend(pattern);
    bytes.extend(tail);
    bytes.extend([3, 0, 0, 0, 0, 0]); // META_EOF
    bytes
}

#[test]
fn pattern_brush_preserves_bitmap_and_suffix_on_write() {
    let pattern: Vec<u8> = (1..=16).collect();
    let bytes = pattern_brush_wmf(8, &pattern, &[0xaa; 6]);
    assert_eq!(bytes.len(), 84);
    let metafile = eikogram_emf_core::parse(&bytes).unwrap();
    let saved = metafile.to_bytes();
    assert_eq!(saved, bytes);
    let reparsed = eikogram_emf_core::parse(&saved).unwrap();
    let WmfRecord::CreatePatternBrush(brush) = &reparsed.as_wmf().unwrap().records()[0] else {
        panic!("expected a typed pattern brush");
    };
    assert_eq!(brush.pattern, pattern);
    assert_eq!(brush.tail, [0xaa; 6]);
}

#[test]
fn pattern_brush_decodes_without_a_suffix() {
    for (side, length) in [(8, 16), (16, 32), (32, 128)] {
        let pattern = vec![0x55; length];
        let bytes = pattern_brush_wmf(side, &pattern, &[]);
        let metafile = eikogram_emf_core::parse(&bytes).unwrap();
        let WmfRecord::CreatePatternBrush(brush) = &metafile.as_wmf().unwrap().records()[0] else {
            panic!("expected a typed {side}x{side} pattern brush");
        };
        assert_eq!(brush.pattern, pattern);
        assert!(brush.tail.is_empty());
        assert_eq!(metafile.to_bytes(), bytes);
    }
}
