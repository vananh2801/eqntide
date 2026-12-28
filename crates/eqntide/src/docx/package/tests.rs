use super::*;

#[test]
fn oversized_compressed_docx_entry_is_rejected() {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    writer.start_file("word/document.xml", opts).unwrap();
    let chunk = vec![b'A'; 1024 * 1024];
    for _ in 0..65 {
        writer.write_all(&chunk).unwrap();
    }
    let zip_bytes = writer.finish().unwrap().into_inner();
    let err = match Package::read(&zip_bytes) {
        Ok(_) => panic!("65 MiB entry must be rejected"),
        Err(e) => e,
    };
    assert!(err.to_string().contains("size limit"));
}

#[test]
fn parallel_package_write_preserves_order_dirs_and_payloads() {
    let mut entries = Vec::new();
    entries.push(Entry {
        name: "word/".into(),
        data: EntryData::Loaded(Vec::new()),
        is_dir: true,
        modified: None,
    });
    for i in 0..40 {
        entries.push(Entry {
            name: format!("word/part_{i:02}.bin"),
            data: EntryData::Loaded(vec![(i % 251) as u8; 512 + i * 17]),
            is_dir: false,
            modified: None,
        });
    }
    let pkg = Package {
        index: entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.name.clone(), i))
            .collect(),
        entries,
        source: None,
    };

    let bytes = pkg.write().unwrap();
    let archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    assert_eq!(archive.len(), 41);
    let roundtrip = Package::read(&bytes).unwrap();
    assert_eq!(roundtrip.entries.len(), 41);
    assert!(roundtrip.entries[0].is_dir);
    assert_eq!(roundtrip.entries[0].name, "word/");
    for i in 0..40 {
        let name = format!("word/part_{i:02}.bin");
        assert_eq!(roundtrip.entries[i + 1].name, name);
        assert_eq!(
            roundtrip.get(&name).unwrap(),
            vec![(i % 251) as u8; 512 + i * 17].as_slice()
        );
    }
}

#[test]
fn lazy_open_defers_untouched_entries_and_rejects_oversized_archive() {
    let temp_dir = tempfile::tempdir().unwrap();
    let dir = temp_dir.path();

    let path = dir.join("sample.docx");
    {
        let mut writer = zip::ZipWriter::new(File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer.add_directory("word/", opts).unwrap();
        writer.start_file("word/document.xml", opts).unwrap();
        writer.write_all(b"<w:document/>").unwrap();
        writer.start_file("word/media/keep.bin", opts).unwrap();
        writer.write_all(b"untouched-media-payload").unwrap();
        writer.finish().unwrap();
    }

    let mut pkg = Package::open(&path).unwrap();
    // Deferred entries are not decompressed until explicitly loaded.
    assert!(pkg.get("word/document.xml").is_none());
    assert!(pkg.get("word/media/keep.bin").is_none());
    assert_eq!(
        pkg.load_xml("word/document.xml").unwrap().unwrap().local,
        "document"
    );
    // Inspecting the XML leaves both original entries deferred.
    assert!(pkg.get("word/document.xml").is_none());
    assert!(pkg.get("word/media/keep.bin").is_none());

    let out_path = dir.join("out.docx");
    pkg.set("word/document.xml", b"<w:document updated=\"1\"/>".to_vec());
    for i in 0..70 {
        pkg.set(
            &format!("word/embeddings/oleObject{i}.bin"),
            vec![i as u8; 64],
        );
    }
    pkg.write_to_file_atomic(&out_path, None).unwrap();

    let roundtrip_bytes = std::fs::read(&out_path).unwrap();
    let roundtrip = Package::read(&roundtrip_bytes).unwrap();
    assert_eq!(
        roundtrip.get("word/document.xml").unwrap(),
        b"<w:document updated=\"1\"/>"
    );
    assert_eq!(
        roundtrip.get("word/media/keep.bin").unwrap(),
        b"untouched-media-payload"
    );
    assert_eq!(
        roundtrip.get("word/embeddings/oleObject69.bin").unwrap(),
        &[69u8; 64]
    );

    // Oversized entry rejection on Package::open
    let bad_path = dir.join("oversized.docx");
    {
        let mut writer = zip::ZipWriter::new(File::create(&bad_path).unwrap());
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer.start_file("word/document.xml", opts).unwrap();
        let chunk = vec![b'B'; 1024 * 1024];
        for _ in 0..65 {
            writer.write_all(&chunk).unwrap();
        }
        writer.finish().unwrap();
    }
    let err = match Package::open(&bad_path) {
        Ok(_) => panic!("65 MiB entry must be rejected"),
        Err(e) => e,
    };
    assert!(err.to_string().contains("size limit"));
}

#[cfg(unix)]
#[test]
fn atomic_write_preserves_private_mode_and_relative_symlink() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let temp_dir = tempfile::tempdir().unwrap();
    let dir = temp_dir.path();
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    let path = dir.join("docs/private.docx");
    zip::ZipWriter::new(File::create(&path).unwrap())
        .finish()
        .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let link = dir.join("alias.docx");
    symlink("docs/private.docx", &link).unwrap();
    let mut pkg = Package::open(&link).unwrap();
    pkg.set("word/document.xml", b"<document/>".to_vec());
    pkg.write_to_file_atomic(&link, None).unwrap();
    assert_eq!(
        std::fs::read_link(&link).unwrap(),
        Path::new("docs/private.docx")
    );
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(Package::open(&path).unwrap().contains("word/document.xml"));
}

#[test]
fn write_to_file_atomic_supports_inplace_and_cancel_leaves_no_temp_files() {
    let temp_dir = tempfile::tempdir().unwrap();
    let dir = temp_dir.path();

    let path = dir.join("inplace.docx");
    {
        let mut writer = zip::ZipWriter::new(File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("word/document.xml", opts).unwrap();
        writer.write_all(b"<w:document>old</w:document>").unwrap();
        writer.start_file("word/media/img.bin", opts).unwrap();
        writer.write_all(b"keep").unwrap();
        writer.finish().unwrap();
    }

    // Cancelled write preserves original file and leaves zero temp files.
    {
        let mut pkg_cancel = Package::open(&path).unwrap();
        pkg_cancel.set(
            "word/document.xml",
            b"<w:document>cancelled</w:document>".to_vec(),
        );
        let stop = AtomicBool::new(true);
        let err = pkg_cancel
            .write_to_file_atomic(&path, Some(&stop))
            .unwrap_err();
        assert!(matches!(err, Error::Cancelled));
    }
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);
    let unchanged = Package::read(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        unchanged.get("word/document.xml").unwrap(),
        b"<w:document>old</w:document>"
    );

    // Successful in-place write replaces destination cleanly without temp files.
    let mut pkg_ok = Package::open(&path).unwrap();
    pkg_ok.set(
        "word/document.xml",
        b"<w:document>new</w:document>".to_vec(),
    );
    pkg_ok.write_to_file_atomic(&path, None).unwrap();
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);
    let updated = Package::read(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        updated.get("word/document.xml").unwrap(),
        b"<w:document>new</w:document>"
    );
    assert_eq!(updated.get("word/media/img.bin").unwrap(), b"keep");
}

#[test]
fn oversized_entry_count_archive_is_rejected_before_allocation() {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for idx in 0..=MAX_DOCX_ENTRIES {
        writer.start_file(format!("e/{idx}"), opts).unwrap();
    }
    let zip_bytes = writer.finish().unwrap().into_inner();

    let read_err = match Package::read(&zip_bytes) {
        Ok(_) => panic!("archive exceeding MAX_DOCX_ENTRIES must be rejected by read"),
        Err(err) => err,
    };
    assert!(read_err.to_string().contains("exceeding maximum limit"));

    let temp_dir = tempfile::tempdir().unwrap();
    let file_path = temp_dir.path().join("entry_bomb.docx");
    std::fs::write(&file_path, &zip_bytes).unwrap();
    let open_err = match Package::open(&file_path) {
        Ok(_) => panic!("archive exceeding MAX_DOCX_ENTRIES must be rejected by open"),
        Err(err) => err,
    };
    assert!(open_err.to_string().contains("exceeding maximum limit"));
}
