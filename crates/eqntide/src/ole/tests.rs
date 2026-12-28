use super::*;

#[test]
fn test_extract_mtef_from_emf_roundtrip() {
    let node = crate::mathml::MathNode::with_children(
        "math",
        vec![crate::mathml::MathNode::leaf("mi", "x")],
    );
    let preview = crate::render::emf::render_emf(&node, 12.0).unwrap();
    let extracted = extract_mtef_from_emf(&preview.emf).expect("MTEF extracted from EMF");
    assert_eq!(extracted[0], 5, "MTEF version should be 5");
    let mathml = crate::mtef::decode::mtef_to_mathml(&extracted).expect("decodes to mathml");
    assert_eq!(mathml.children[0].children[0].text, "x");
}

#[test]
fn test_make_and_extract_ole_roundtrip_small_and_large() {
    // Small stream (< 4096 bytes -> MiniStream)
    let eq_small = vec![
        0x05, 0x00, 0x00, 0x05, 0x00, b'D', b'S', b'M', b'T', b'5', 0x00, 0x00, 0x0A, 0x01, 0x00,
        0x00,
    ];
    let native_small = crate::mtef::make_equation_native(&[0x02, 0x00, 0x83, b'x', 0x00]);
    let ole_small = make_ole(&native_small).unwrap();
    let extracted_small = extract_mtef_from_ole(&ole_small).unwrap();
    assert_eq!(extracted_small[0], 5);
    assert!(extracted_small.len() > 12);
    let _ = eq_small;

    // Large stream (>= 4096 bytes -> regular FAT sectors)
    let large_payload = vec![0x02; 5000];
    let native_large = crate::mtef::make_equation_native(&large_payload);
    let ole_large = make_ole(&native_large).unwrap();
    let extracted_large = extract_mtef_from_ole(&ole_large).unwrap();
    assert_eq!(extracted_large.len(), native_large.len() - 28);
}

#[test]
fn reads_equation_native_at_the_mini_stream_boundary() {
    for payload_len in [MINI_CUTOFF - 29, MINI_CUTOFF - 28] {
        let payload = vec![0xA5; payload_len];
        let native = crate::mtef::make_equation_native(&payload);
        let ole = make_ole(&native).unwrap();

        assert_eq!(read_ole_stream(&ole, MTEF_STREAM_NAMES), Some(native));
        assert_eq!(
            extract_mtef_from_ole(&ole),
            Some(crate::mtef::build_mtef(&payload))
        );
    }
}

#[test]
fn reads_streams_across_fat_and_mini_fat_chains() {
    let mini_payload = vec![0x11; MINI_SECTOR * 3 + 7];
    let large_payload = vec![0x22; SECTOR * 3 + 19];
    for payload in [&mini_payload, &large_payload] {
        let native = crate::mtef::make_equation_native(payload);
        let ole = make_ole(&native).unwrap();

        assert_eq!(read_ole_stream(&ole, MTEF_STREAM_NAMES), Some(native));
        assert_eq!(
            extract_mtef_from_ole(&ole),
            Some(crate::mtef::build_mtef(payload))
        );
    }
}

#[test]
fn rejects_malformed_compound_files_without_panicking() {
    assert_eq!(read_ole_stream(&[], MTEF_STREAM_NAMES), None);
    assert_eq!(read_ole_stream(&MAGIC, MTEF_STREAM_NAMES), None);

    let native = crate::mtef::make_equation_native(&[5, 0, 0]);
    let mut ole = make_ole(&native).unwrap();
    ole[0] = 0;
    assert_eq!(read_ole_stream(&ole, MTEF_STREAM_NAMES), None);

    let truncated = &make_ole(&native).unwrap()[..SECTOR];
    assert_eq!(read_ole_stream(truncated, MTEF_STREAM_NAMES), None);
}

#[test]
fn oversized_multi_chunk_emf_and_wmf_mtef_streams_are_rejected() {
    let build_emf = |chunk_count: usize, chunk_len: usize| {
        let mut emf = vec![0u8; 88];
        put_u32(&mut emf, 0, 1); // EMR_HEADER
        put_u32(&mut emf, 4, 88);
        put_u32(&mut emf, 40, 0x464D_4520); // " EMF"
        let total_bytes = (chunk_count * chunk_len) as u32;
        for idx in 0..chunk_count {
            let mut comment = Vec::with_capacity(18 + chunk_len);
            comment.extend_from_slice(b"AppsMFCC");
            comment.extend_from_slice(&[0u8; 2]);
            comment.extend_from_slice(&total_bytes.to_le_bytes());
            comment.extend_from_slice(&(chunk_len as u32).to_le_bytes());
            let fill = if idx == 0 { 5u8 } else { 0u8 };
            comment.resize(18 + chunk_len, fill);
            let padded_len = (comment.len() + 3) & !3;
            let record_size = 12 + padded_len;
            emf.extend_from_slice(&0x0000_0046u32.to_le_bytes()); // EMR_COMMENT
            emf.extend_from_slice(&(record_size as u32).to_le_bytes());
            emf.extend_from_slice(&(comment.len() as u32).to_le_bytes());
            emf.extend_from_slice(&comment);
            emf.resize(emf.len() + (padded_len - comment.len()), 0);
        }
        emf
    };

    let valid_emf = build_emf(2, 64);
    assert_eq!(extract_mtef_from_emf(&valid_emf).unwrap().len(), 128);
    let oversized_emf = build_emf(5, 1024 * 1024);
    assert!(extract_mtef_from_emf(&oversized_emf).is_none());

    let build_wmf = |chunk_count: usize, chunk_len: usize| {
        let mut wmf = vec![0u8; 18]; // standard METAHEADER
        let total_bytes = (chunk_count * chunk_len) as u32;
        for idx in 0..chunk_count {
            let mut chunk = Vec::with_capacity(18 + chunk_len);
            chunk.extend_from_slice(b"AppsMFCC");
            chunk.extend_from_slice(&[0u8; 2]);
            chunk.extend_from_slice(&total_bytes.to_le_bytes());
            chunk.extend_from_slice(&(chunk_len as u32).to_le_bytes());
            let fill = if idx == 0 { 5u8 } else { 0u8 };
            chunk.resize(18 + chunk_len, fill);
            let byte_len = chunk.len();
            let padded_len = (byte_len + 1) & !1;
            let record_words = (10 + padded_len) / 2;
            wmf.extend_from_slice(&(record_words as u32).to_le_bytes());
            wmf.extend_from_slice(&0x0626u16.to_le_bytes()); // META_ESCAPE
            wmf.extend_from_slice(&15u16.to_le_bytes()); // MFCOMMENT
            wmf.extend_from_slice(&(byte_len as u16).to_le_bytes());
            wmf.extend_from_slice(&chunk);
            if padded_len > byte_len {
                wmf.push(0);
            }
        }
        wmf
    };

    let valid_wmf = build_wmf(2, 64);
    assert_eq!(extract_mtef_from_wmf(&valid_wmf).unwrap().len(), 128);
    let oversized_wmf = build_wmf(75, 60_000);
    assert!(extract_mtef_from_wmf(&oversized_wmf).is_none());
}
