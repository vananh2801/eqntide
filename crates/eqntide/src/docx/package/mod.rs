//! Read and atomically write DOCX packages while preserving entry order.
//!
//! ZIP directory -> loaded or deferred entries -> edited parts -> sibling ZIP -> destination

mod xml_helpers;

use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Cursor, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;

use crate::error::{Error, Result};
use crate::xml::{self, Element};

pub(crate) use xml_helpers::{add_relationship, ensure_default_extension};
pub(super) use xml_helpers::{collect_override_part_names, ensure_content_type_indexed};

const MAX_DOCX_ENTRIES: usize = 16_384;
const MAX_DOCX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_DOCX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;
const STREAM_COMPRESS_BATCH: usize = 64;

/// Storage backing for one ZIP entry.
pub(super) enum EntryData {
    Loaded(Vec<u8>),
    Deferred { archive_index: usize },
    Removed,
}

/// One entry of the ZIP container, kept in its original position.
pub(super) struct Entry {
    pub(super) name: String,
    pub(super) data: EntryData,
    pub(super) is_dir: bool,
    pub(super) modified: Option<zip::DateTime>,
}

/// Read-only view combining [`Package`] with a transient per-chunk cache of
/// lazily decompressed entries for lock-free `rayon` reads.
pub(super) struct PartLookup<'a> {
    pub(super) pkg: &'a Package,
    pub(super) cache: &'a HashMap<String, Vec<u8>>,
}

impl<'a> PartLookup<'a> {
    pub(super) fn get(&self, name: &str) -> Option<&[u8]> {
        self.cache
            .get(name)
            .map(Vec::as_slice)
            .or_else(|| self.pkg.get(name))
    }
}

/// In-memory or file-backed lazy view of the `.docx` package (original entry order preserved).
pub(super) struct Package {
    pub(super) entries: Vec<Entry>,
    pub(super) index: HashMap<String, usize>,
    source: Option<zip::ZipArchive<BufReader<File>>>,
}

impl Package {
    pub(super) fn read(input: &[u8]) -> Result<Self> {
        let mut archive = zip::ZipArchive::new(Cursor::new(input))?;
        if archive.len() > MAX_DOCX_ENTRIES {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "DOCX archive contains {} entries, exceeding maximum limit of {MAX_DOCX_ENTRIES}",
                    archive.len()
                ),
            )));
        }
        let mut pkg = Package {
            entries: Vec::with_capacity(archive.len()),
            index: HashMap::new(),
            source: None,
        };
        let mut total_uncompressed: u64 = 0;
        for i in 0..archive.len() {
            let entry_file = archive.by_index(i)?;
            let name = entry_file.name()?.into_owned();
            let is_dir = entry_file.is_dir();
            let modified = entry_file.last_modified();
            let mut data = Vec::new();
            if !is_dir {
                if entry_file.size() > MAX_DOCX_ENTRY_BYTES {
                    return Err(Error::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("ZIP entry '{name}' exceeds maximum uncompressed size limit"),
                    )));
                }
                data = read_bounded_zip_entry(entry_file, &name)?;
                total_uncompressed = total_uncompressed.saturating_add(data.len() as u64);
                if total_uncompressed > MAX_DOCX_TOTAL_BYTES {
                    return Err(Error::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "DOCX archive exceeds maximum total decompressed size limit",
                    )));
                }
            }
            match pkg.index.get(&name) {
                // Duplicate names: the last entry wins, like Python's ZipFile.read.
                Some(&idx) => {
                    pkg.entries[idx].data = EntryData::Loaded(data);
                    pkg.entries[idx].modified = modified;
                }
                None => {
                    pkg.index.insert(name.clone(), pkg.entries.len());
                    pkg.entries.push(Entry {
                        name,
                        data: EntryData::Loaded(data),
                        is_dir,
                        modified,
                    });
                }
            }
        }
        Ok(pkg)
    }

    /// Open a `.docx` archive on disk lazily, scanning only central-directory
    /// metadata and deferring entry decompression until [`load_xml`](Self::load_xml) or
    /// [`load_transient_batch`](Self::load_transient_batch).
    pub(super) fn open(path: &Path) -> Result<Self> {
        let file = File::open(path)?;
        let mut archive = zip::ZipArchive::new(BufReader::new(file))?;
        if archive.len() > MAX_DOCX_ENTRIES {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "DOCX archive contains {} entries, exceeding maximum limit of {MAX_DOCX_ENTRIES}",
                    archive.len()
                ),
            )));
        }
        let mut pkg = Package {
            entries: Vec::with_capacity(archive.len()),
            index: HashMap::new(),
            source: None,
        };
        let mut total_declared: u64 = 0;
        for i in 0..archive.len() {
            let entry_file = archive.by_index_raw(i)?;
            let name = entry_file.name()?.into_owned();
            let is_dir = entry_file.is_dir();
            let modified = entry_file.last_modified();
            let size = entry_file.size();
            if !is_dir {
                if size > MAX_DOCX_ENTRY_BYTES {
                    return Err(Error::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("ZIP entry '{name}' exceeds maximum uncompressed size limit"),
                    )));
                }
                total_declared = total_declared.saturating_add(size);
                if total_declared > MAX_DOCX_TOTAL_BYTES {
                    return Err(Error::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "DOCX archive exceeds maximum total decompressed size limit",
                    )));
                }
            }
            let entry_data = EntryData::Deferred { archive_index: i };
            match pkg.index.get(&name) {
                Some(&idx) => {
                    pkg.entries[idx].data = entry_data;
                    pkg.entries[idx].is_dir = is_dir;
                    pkg.entries[idx].modified = modified;
                }
                None => {
                    pkg.index.insert(name.clone(), pkg.entries.len());
                    pkg.entries.push(Entry {
                        name,
                        data: entry_data,
                        is_dir,
                        modified,
                    });
                }
            }
        }
        pkg.source = Some(archive);
        Ok(pkg)
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }

    pub(super) fn get(&self, name: &str) -> Option<&[u8]> {
        let &idx = self.index.get(name)?;
        match &self.entries[idx].data {
            EntryData::Loaded(data) => Some(data.as_slice()),
            EntryData::Deferred { .. } | EntryData::Removed => None,
        }
    }

    /// Parse a part without retaining decompressed input or marking it modified.
    pub(super) fn load_xml(&mut self, name: &str) -> Result<Option<Element>> {
        let Some(&idx) = self.index.get(name) else {
            return Ok(None);
        };
        match &self.entries[idx].data {
            EntryData::Loaded(data) => xml::parse(data).map(Some),
            EntryData::Deferred { archive_index } => {
                xml::parse(&self.read_deferred(*archive_index)?).map(Some)
            }
            EntryData::Removed => Ok(None),
        }
    }

    /// Decompress a transient batch of deferred entries into a caller-owned map
    /// without caching them permanently inside `self.entries`.
    pub(super) fn load_transient_batch<'a>(
        &mut self,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Result<HashMap<String, Vec<u8>>> {
        let mut out = HashMap::new();
        for name in names {
            if out.contains_key(name) {
                continue;
            }
            let Some(&idx) = self.index.get(name) else {
                continue;
            };
            if let EntryData::Deferred { archive_index, .. } = self.entries[idx].data {
                let data = self.read_deferred(archive_index)?;
                out.insert(name.to_owned(), data);
            }
        }
        Ok(out)
    }

    pub(super) fn part_names(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|entry| !entry.is_dir && !matches!(entry.data, EntryData::Removed))
            .map(|entry| entry.name.clone())
            .collect()
    }

    pub(super) fn remove(&mut self, name: &str) -> bool {
        if let Some(idx) = self.index.remove(name) {
            self.entries[idx].data = EntryData::Removed;
            true
        } else {
            false
        }
    }

    /// Replace the content of `name`, or append it as a new entry.
    pub(super) fn set(&mut self, name: &str, data: Vec<u8>) {
        match self.index.get(name) {
            Some(&i) => {
                self.entries[i].data = EntryData::Loaded(data);
            }
            None => {
                self.index.insert(name.to_owned(), self.entries.len());
                self.entries.push(Entry {
                    name: name.to_owned(),
                    data: EntryData::Loaded(data),
                    is_dir: false,
                    modified: None,
                });
            }
        }
    }

    pub(super) fn write(&self) -> Result<Vec<u8>> {
        let loaded_entries: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|entry| !matches!(entry.data, EntryData::Removed))
            .collect();
        if loaded_entries.len() < 16 || rayon::current_num_threads() <= 1 {
            return write_entries_zip_refs(&loaded_entries);
        }

        let chunk_size =
            (loaded_entries.len() / (rayon::current_num_threads().max(1) * 2)).clamp(8, 64);
        let chunks: Vec<Result<Vec<u8>>> = loaded_entries
            .par_chunks(chunk_size)
            .map(write_entries_zip_refs)
            .collect();

        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for chunk_res in chunks {
            let chunk_bytes = chunk_res?;
            let mut archive = zip::ZipArchive::new(Cursor::new(chunk_bytes))?;
            for i in 0..archive.len() {
                let file = archive.by_index(i)?;
                writer.raw_copy_file(file)?;
            }
        }
        Ok(writer.finish()?.into_inner())
    }

    /// Stream the package directly to `output_path` via a sibling temporary file,
    /// passing untouched entries through without decompression and compressing
    /// modified/new entries in bounded parallel batches.
    pub(super) fn write_to_file_atomic(
        &mut self,
        output_path: &Path,
        cancel: Option<&AtomicBool>,
    ) -> Result<()> {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(Error::Cancelled);
        }
        // rename replaces a symlink itself. Follow the final link as a normal
        // file write would, including relative links to a new destination.
        let mut destination = output_path.to_owned();
        let mut followed_links = HashSet::new();
        let permissions = loop {
            match std::fs::symlink_metadata(&destination) {
                Ok(meta) if meta.is_symlink() => {
                    if !followed_links.insert(destination.clone()) || followed_links.len() > 40 {
                        return Err(Error::Io(std::io::Error::other("too many output symlinks")));
                    }
                    let target = std::fs::read_link(&destination)?;
                    destination.pop();
                    destination.push(target);
                }
                Ok(meta) if meta.is_file() => {
                    // Respect existing write restrictions before replacing the inode.
                    OpenOptions::new().write(true).open(&destination)?;
                    break Some(meta.permissions());
                }
                Ok(_) => {
                    return Err(Error::Io(std::io::Error::other(
                        "expected a regular output file",
                    )))
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => break None,
                Err(err) => return Err(err.into()),
            }
        };
        let parent = destination
            .parent()
            .filter(|directory| !directory.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent)?;

        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        {
            let mut writer = zip::ZipWriter::new(BufWriter::new(temporary.as_file_mut()));
            let mut loaded_batch: Vec<usize> = Vec::with_capacity(STREAM_COMPRESS_BATCH);

            for idx in 0..self.entries.len() {
                if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                    return Err(Error::Cancelled);
                }
                match &self.entries[idx].data {
                    EntryData::Removed => continue,
                    EntryData::Loaded(_) if !self.entries[idx].is_dir => {
                        loaded_batch.push(idx);
                        if loaded_batch.len() >= STREAM_COMPRESS_BATCH {
                            flush_loaded_batch(&self.entries, &mut loaded_batch, &mut writer)?;
                        }
                    }
                    EntryData::Loaded(_) | EntryData::Deferred { .. } => {
                        if !loaded_batch.is_empty() {
                            flush_loaded_batch(&self.entries, &mut loaded_batch, &mut writer)?;
                        }
                        let entry = &self.entries[idx];
                        if entry.is_dir {
                            let mut opts = zip::write::SimpleFileOptions::default()
                                .compression_method(zip::CompressionMethod::Deflated);
                            if let Some(modified) = entry.modified {
                                opts = opts.last_modified_time(modified);
                            }
                            writer.add_directory(entry.name.as_str(), opts)?;
                        } else if let EntryData::Deferred { archive_index, .. } = entry.data {
                            let archive = self.source.as_mut().ok_or_else(|| {
                                Error::Io(std::io::Error::new(
                                    std::io::ErrorKind::InvalidInput,
                                    "missing source archive for deferred entry",
                                ))
                            })?;
                            let file = archive.by_index_raw(archive_index)?;
                            writer.raw_copy_file(file)?;
                        }
                    }
                }
            }
            if !loaded_batch.is_empty() {
                flush_loaded_batch(&self.entries, &mut loaded_batch, &mut writer)?;
            }
            if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                return Err(Error::Cancelled);
            }
            let buf_writer = writer.finish()?;
            let file = buf_writer
                .into_inner()
                .map_err(|error| Error::Io(error.into_error()))?;
            if let Some(permissions) = permissions {
                file.set_permissions(permissions)?;
            }
            file.sync_all()?;
        }

        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(Error::Cancelled);
        }
        // Close the source archive handle before replacing `output_path` (required on Windows for in-place overwrite).
        self.source = None;
        temporary.persist(&destination).map_err(|err| err.error)?;
        Ok(())
    }
    // Read one original entry without changing its backing. Validating the
    // actual size against the size counted by open() keeps its total valid.
    fn read_deferred(&mut self, archive_index: usize) -> Result<Vec<u8>> {
        let archive = self.source.as_mut().ok_or_else(|| {
            Error::Io(std::io::Error::other(
                "missing source archive for deferred entry",
            ))
        })?;
        let file = archive.by_index(archive_index)?;
        let size = file.size();
        if size > MAX_DOCX_ENTRY_BYTES {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "ZIP entry exceeds maximum uncompressed size limit",
            )));
        }
        let mut bytes = Vec::new();
        file.take(size + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != size {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "ZIP entry size differs from its directory record",
            )));
        }
        Ok(bytes)
    }
}

fn read_bounded_zip_entry<R: Read>(entry_file: R, name: &str) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    entry_file
        .take(MAX_DOCX_ENTRY_BYTES + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > MAX_DOCX_ENTRY_BYTES {
        return Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("ZIP entry '{name}' exceeds maximum uncompressed size limit"),
        )));
    }
    Ok(data)
}

fn flush_loaded_batch<W: Write + std::io::Seek>(
    entries: &[Entry],
    batch_indices: &mut Vec<usize>,
    writer: &mut zip::ZipWriter<W>,
) -> Result<()> {
    let refs: Vec<&Entry> = batch_indices.iter().map(|&i| &entries[i]).collect();
    if refs.len() < 16 || rayon::current_num_threads() <= 1 {
        write_entries_into_writer(&refs, writer)?;
    } else {
        let chunk_size = (refs.len() / rayon::current_num_threads().max(1)).clamp(4, 16);
        let chunks: Vec<Result<Vec<u8>>> = refs
            .par_chunks(chunk_size)
            .map(write_entries_zip_refs)
            .collect();
        for chunk_res in chunks {
            let chunk_bytes = chunk_res?;
            let mut archive = zip::ZipArchive::new(Cursor::new(chunk_bytes))?;
            for i in 0..archive.len() {
                let file = archive.by_index(i)?;
                writer.raw_copy_file(file)?;
            }
        }
    }
    batch_indices.clear();
    Ok(())
}

fn write_entries_into_writer<W: Write + std::io::Seek>(
    entries: &[&Entry],
    writer: &mut zip::ZipWriter<W>,
) -> Result<()> {
    for &entry in entries {
        let mut opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        if let Some(modified) = entry.modified {
            opts = opts.last_modified_time(modified);
        }
        if entry.is_dir {
            writer.add_directory(entry.name.as_str(), opts)?;
        } else {
            let EntryData::Loaded(ref data) = entry.data else {
                return Err(Error::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("cannot compress non-loaded entry '{}'", entry.name),
                )));
            };
            writer.start_file(entry.name.as_str(), opts)?;
            writer.write_all(data)?;
        }
    }
    Ok(())
}

fn write_entries_zip_refs(entries: &[&Entry]) -> Result<Vec<u8>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    write_entries_into_writer(entries, &mut writer)?;
    Ok(writer.finish()?.into_inner())
}

#[cfg(test)]
mod tests;
