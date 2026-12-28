use super::*;

#[test]
fn real_upgrade_samples_recover_the_original_equation() {
    for (ole, emf) in [
        (
            &include_bytes!("../../../../tests/fixtures/legacy_preview/angle.ole")[..],
            &include_bytes!("../../../../tests/fixtures/legacy_preview/angle.emf")[..],
        ),
        (
            &include_bytes!("../../../../tests/fixtures/legacy_preview/fraction.ole")[..],
            &include_bytes!("../../../../tests/fixtures/legacy_preview/fraction.emf")[..],
        ),
        (
            &include_bytes!("../../../../tests/fixtures/legacy_preview/system.ole")[..],
            &include_bytes!("../../../../tests/fixtures/legacy_preview/system.emf")[..],
        ),
    ] {
        let original = extract_mtef_from_ole(ole).unwrap();
        let broken = extract_mtef_from_emf(emf).unwrap();
        assert_ne!(broken, original);
        let repaired = repair_legacy_metafile_mtef(broken.clone(), Some(ole));
        assert_eq!(repaired, original);
        assert!(crate::mtef::decode::mtef_to_mathml(&repaired).is_some());
        assert_eq!(repair_legacy_metafile_mtef(broken.clone(), None), broken);
    }
}

#[test]
fn crafted_cfb_headers_and_cycles_fail_cleanly_without_oom_or_hang() {
    // 1. Oversized mini_cutoff + huge directory stream size must fail cleanly.
    let mut bad_cutoff = vec![0u8; 1024];
    bad_cutoff[0..8].copy_from_slice(&MAGIC);
    put_u16(&mut bad_cutoff, 30, 9);
    put_u16(&mut bad_cutoff, 32, 6);
    put_u32(&mut bad_cutoff, 56, u32::MAX);
    assert!(read_ole_stream(&bad_cutoff, MTEF_STREAM_NAMES).is_none());

    // 2. Huge num_difat_sects with self-referencing DIFAT sector 0 must not loop.
    let mut cyclic_difat = vec![0u8; 1024];
    cyclic_difat[0..8].copy_from_slice(&MAGIC);
    put_u16(&mut cyclic_difat, 30, 9);
    put_u16(&mut cyclic_difat, 32, 6);
    put_u32(&mut cyclic_difat, 56, 4096);
    put_u32(&mut cyclic_difat, 68, 0);
    put_u32(&mut cyclic_difat, 72, u32::MAX);
    for i in 0..CFB_HEADER_DIFAT_ENTRIES {
        put_u32(&mut cyclic_difat, 76 + i * 4, FREESECT);
    }
    assert!(read_ole_stream(&cyclic_difat, MTEF_STREAM_NAMES).is_none());

    // 3. Valid make_ole -> extract_mtef_from_ole and MathML decode round-trip stay intact.
    let mml = crate::MathNode::parse("<math><mi>x</mi></math>").unwrap();
    let eq_bytes = crate::mtef::encode::mathml_to_mtef_bytes(&mml).unwrap();
    let native = crate::mtef::make_equation_native(&eq_bytes);
    let ole = make_ole(&native).unwrap();
    let extracted = extract_mtef_from_ole(&ole).unwrap();
    assert_eq!(extracted, native[28..]);
    assert!(crate::mtef::decode::ole_to_mathml(&ole).is_some());

    // 4. Oversized DirItem.size on an otherwise valid OLE is clamped/rejected cleanly.
    let mut oversized_dir = ole.clone();
    let mut patched = false;
    for chunk in oversized_dir.as_chunks_mut::<128>().0 {
        if chunk.starts_with(b"E\0q\0u\0a\0t\0i\0o\0n\0 \0N\0a\0t\0i\0v\0e\0") {
            put_u32(chunk, 120, u32::MAX);
            patched = true;
        }
    }
    assert!(patched);
    let _ = read_ole_stream(&oversized_dir, MTEF_STREAM_NAMES);
}
