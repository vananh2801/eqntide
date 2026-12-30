//! Three-layer dynamic TikZ completion vocabulary: template/code, bundles, and TeX probes.
//!
//! ```text
//! Template + Code ──► Layer 1 (local defs) + deps
//!                       ├──► Layer 2 (bundled package/library tables)
//!                       └──► Layer 3 (async kpsewhich + .sty/.code.tex cache)
//!                                    └──► merged ExtraVocabulary for completion
//! ```

mod cwl;
mod extract;
mod packages;
mod tex_probe;

use super::catalog::ExtraVocabulary;
use crate::{app::App, i18n::TextKey, status::StatusMessage, Event};
use cwl::{CachedCwlFile, CwlFileEntry};
use extract::{
    extract_dependencies, extract_symbols, ExtractMode, ExtractedDeps, ExtractedSymbols,
};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use tex_probe::{probe_targets, CachedProbeEntry, ProbeTarget};

pub(crate) use tex_probe::TikzVocabUpdate;

/// Cached dynamic vocabulary derived from user `.cwl` files, template, code, and TeX probes.
#[derive(Default)]
pub(super) struct TikzVocab {
    last_template: String,
    last_code_revision: u64,
    initialized: bool,
    active_deps: ExtractedDeps,
    local_symbols: ExtractedSymbols,
    bundle_symbols: ExtractedSymbols,
    cwl_dir_override: Option<PathBuf>,
    cwl_cache: HashMap<PathBuf, CachedCwlFile>,
    cwl_files: Vec<CwlFileEntry>,
    cwl_symbols: ExtractedSymbols,
    cwl_loaded: bool,
    probed_cache: HashMap<ProbeTarget, CachedProbeEntry>,
    in_flight: HashSet<ProbeTarget>,
    kpsewhich_unavailable: bool,
    merged: ExtractedSymbols,
    dirty: bool,
}

impl TikzVocab {
    /// Synchronizes user `.cwl`, Layer 1, and Layer 2 entries and returns uncached TeX probe targets.
    pub(super) fn sync(
        &mut self,
        template: &str,
        code: &str,
        code_revision: u64,
    ) -> Vec<ProbeTarget> {
        if !self.cwl_loaded {
            self.load_cwl_files();
        }
        if !self.initialized
            || self.last_template != template
            || self.last_code_revision != code_revision
        {
            self.initialized = true;
            self.last_template.clear();
            self.last_template.push_str(template);
            self.last_code_revision = code_revision;

            let mut deps = extract_dependencies(template);
            merge_deps(&mut deps, extract_dependencies(code));
            self.active_deps = deps;

            let mut local = extract_symbols(template, ExtractMode::User);
            local.extend_unique(extract_symbols(code, ExtractMode::User));
            self.local_symbols = local;

            self.bundle_symbols = collect_bundled_symbols(&self.active_deps);
            self.dirty = true;
        }

        if self.dirty {
            self.rebuild_merged();
            self.dirty = false;
        }

        if self.kpsewhich_unavailable {
            return Vec::new();
        }

        let mut pending = Vec::new();
        for target in active_probe_targets(&self.active_deps) {
            if !target.should_skip_probe()
                && !self.probed_cache.contains_key(&target)
                && self.in_flight.insert(target.clone())
            {
                pending.push(target);
            }
        }
        pending
    }

    /// Incorporates background `kpsewhich` scan results and refreshes the merged snapshot.
    pub(super) fn apply_probe_update(&mut self, update: TikzVocabUpdate) {
        if update.kpsewhich_unavailable {
            self.kpsewhich_unavailable = true;
            self.in_flight.clear();
            return;
        }
        for (target, entry) in update.entries {
            self.in_flight.remove(&target);
            self.probed_cache.insert(target, entry);
        }
        self.rebuild_merged();
        self.dirty = false;
    }

    /// Forces immediate resynchronization after editing or resetting the figure template.
    pub(super) fn invalidate_template(&mut self) {
        self.probed_cache.retain(|_, entry| !entry.is_stale());
        self.cwl_loaded = false;
        self.initialized = false;
        self.dirty = true;
    }

    /// Imports user `.cwl` files into the managed CWL directory and refreshes the vocabulary.
    pub(super) fn import_cwl_files(&mut self, sources: &[PathBuf]) -> io::Result<usize> {
        let dir = self.resolved_cwl_dir().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "EqnTide configuration directory is unavailable",
            )
        })?;
        let count = cwl::import_cwl_files_into(&dir, sources)?;
        if count > 0 {
            self.load_cwl_files();
            self.rebuild_merged();
            self.dirty = false;
        }
        Ok(count)
    }

    /// Removes one managed `.cwl` file and immediately refreshes completion symbols.
    pub(super) fn remove_cwl_file(&mut self, path: &Path) -> io::Result<()> {
        let dir = self.resolved_cwl_dir().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "EqnTide configuration directory is unavailable",
            )
        })?;
        cwl::remove_cwl_file_in(&dir, path)?;
        self.load_cwl_files();
        self.rebuild_merged();
        self.dirty = false;
        Ok(())
    }

    /// Reloads the managed `.cwl` file list and cached completion symbols from disk.
    pub(super) fn refresh_cwl_files(&mut self) {
        self.load_cwl_files();
        self.rebuild_merged();
        self.dirty = false;
    }

    /// Returns the sorted list of managed `.cwl` files.
    pub(super) fn cwl_files(&mut self) -> &[CwlFileEntry] {
        if !self.cwl_loaded {
            self.load_cwl_files();
            self.rebuild_merged();
            self.dirty = false;
        }
        &self.cwl_files
    }

    /// Keeps the local `.cwl` and TeX probe caches while dropping per-figure template state.
    pub(super) fn reset_for_figure(&mut self) {
        self.initialized = false;
        self.dirty = true;
        self.active_deps = ExtractedDeps::default();
        self.local_symbols = ExtractedSymbols::default();
        self.bundle_symbols = ExtractedSymbols::default();
        self.merged = ExtractedSymbols::default();
    }

    /// Overrides the managed CWL directory for isolated tests.
    #[cfg(test)]
    pub(super) fn set_cwl_dir(&mut self, dir: PathBuf) {
        self.cwl_dir_override = Some(dir);
        self.cwl_cache.clear();
        self.cwl_loaded = false;
        self.dirty = true;
    }

    /// Returns the last code revision synced into the vocabulary.
    pub(super) fn last_code_revision(&self) -> u64 {
        self.last_code_revision
    }

    /// Returns the merged user `.cwl`, bundle, template, and probe slices for completion.
    pub(super) fn extra(&self) -> ExtraVocabulary<'_> {
        ExtraVocabulary {
            commands: &self.merged.commands,
            environments: &self.merged.environments,
            option_keys: &self.merged.option_keys,
        }
    }

    fn resolved_cwl_dir(&self) -> Option<PathBuf> {
        if let Some(dir) = &self.cwl_dir_override {
            return Some(dir.clone());
        }
        #[cfg(not(test))]
        {
            cwl::default_cwl_dir()
        }
        #[cfg(test)]
        {
            None
        }
    }

    fn load_cwl_files(&mut self) {
        self.cwl_loaded = true;
        if let Some(dir) = self.resolved_cwl_dir() {
            self.cwl_files = cwl::list_cwl_files(&dir);
            self.cwl_symbols = cwl::load_cwl_directory(&dir, &mut self.cwl_cache);
        } else {
            self.cwl_files.clear();
            self.cwl_symbols = ExtractedSymbols::default();
        }
        self.dirty = true;
    }

    fn rebuild_merged(&mut self) {
        let mut merged = self.cwl_symbols.clone();
        merged.extend_unique(self.bundle_symbols.clone());
        merged.extend_unique(self.local_symbols.clone());
        for target in active_probe_targets(&self.active_deps) {
            if let Some(cached) = self.probed_cache.get(&target) {
                merged.extend_unique(cached.symbols.clone());
            }
        }
        self.merged = merged;
    }
}

impl App {
    /// Opens a background file dialog to import one or more user `.cwl` completion files.
    pub(super) fn spawn_tikz_cwl_picker(&mut self) {
        self.dismiss_tikz_completion();
        let sender = self.tx.clone();
        let filter = self.tr(TextKey::TikzCwlFilter);
        let _ = std::thread::Builder::new()
            .name("tikz-cwl-picker".into())
            .spawn(move || {
                if let Some(paths) = rfd::FileDialog::new()
                    .add_filter(filter, &["cwl"])
                    .pick_files()
                {
                    let _ = sender.send(Event::TikzCwlPaths(paths));
                }
            });
    }

    /// Imports user-selected `.cwl` files and reports the result in the TikZ status bar.
    pub(in crate::app) fn handle_tikz_cwl_paths(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        match self.tikz.vocab.import_cwl_files(&paths) {
            Ok(0) => {}
            Ok(count) => {
                self.tikz.cwl_error = None;
                self.tikz.set_notice(StatusMessage::format(
                    TextKey::TikzCwlAdded,
                    &[("count", &count.to_string())],
                ));
            }
            Err(error) => {
                let message =
                    StatusMessage::format(TextKey::TikzCwlError, &[("error", &error.to_string())]);
                self.tikz.cwl_error = Some(message.clone());
                self.tikz.set_notice(message);
            }
        }
    }

    /// Removes one managed `.cwl` file and updates the inline CWL list and completion vocabulary.
    pub(super) fn remove_tikz_cwl_file(&mut self, path: &Path) {
        match self.tikz.vocab.remove_cwl_file(path) {
            Ok(()) => {
                self.tikz.cwl_error = None;
            }
            Err(error) => {
                let message = StatusMessage::format(
                    TextKey::TikzCwlRemoveError,
                    &[("error", &error.to_string())],
                );
                self.tikz.cwl_error = Some(message.clone());
                self.tikz.set_notice(message);
            }
        }
    }
    /// Refreshes template/package vocabulary and dispatches any uncached TeX probes asynchronously.
    pub(super) fn sync_tikz_vocab(&mut self) {
        let code_revision = if self.tikz.is_editing_template() {
            self.tikz.vocab.last_code_revision()
        } else {
            let code = &self.tikz.source.code;
            self.tikz.layout.analysis(code);
            self.tikz.layout.revision()
        };
        let active_template = self
            .tikz
            .template_draft
            .as_deref()
            .unwrap_or(&self.tikz.source.template);
        let pending = self
            .tikz
            .vocab
            .sync(active_template, &self.tikz.source.code, code_revision);
        #[cfg(not(test))]
        if !pending.is_empty() {
            let sender = self.tx.clone();
            let _ = std::thread::Builder::new()
                .name("tikz-vocab-probe".into())
                .spawn(move || {
                    let update = probe_targets(pending);
                    let _ = sender.send(Event::TikzVocabLoaded(Box::new(update)));
                });
        }
        #[cfg(test)]
        let _ = (pending, &self.tx, probe_targets, Event::TikzVocabLoaded);
    }

    /// Merges background TeX Live / MiKTeX scan results into the active TikZ vocabulary.
    pub(in crate::app) fn handle_tikz_vocab_loaded(&mut self, update: TikzVocabUpdate) {
        self.tikz.vocab.apply_probe_update(update);
    }
}

fn merge_deps(target: &mut ExtractedDeps, incoming: ExtractedDeps) {
    merge_unique_strings(&mut target.packages, incoming.packages);
    merge_unique_strings(&mut target.tikz_libraries, incoming.tikz_libraries);
    merge_unique_strings(&mut target.pgfplots_libraries, incoming.pgfplots_libraries);
}

fn merge_unique_strings(target: &mut Vec<String>, incoming: Vec<String>) {
    let mut seen: HashSet<String> = target.iter().cloned().collect();
    for item in incoming {
        if seen.insert(item.clone()) {
            target.push(item);
        }
    }
}

fn collect_bundled_symbols(deps: &ExtractedDeps) -> ExtractedSymbols {
    let mut symbols = ExtractedSymbols::default();
    for package in &deps.packages {
        if let Some(bundle) = packages::package_bundle(package) {
            append_bundle(&mut symbols, bundle);
        }
    }
    for library in &deps.tikz_libraries {
        if let Some(bundle) = packages::tikz_library_bundle(library) {
            append_bundle(&mut symbols, bundle);
        }
    }
    for library in &deps.pgfplots_libraries {
        if let Some(bundle) = packages::pgfplots_library_bundle(library) {
            append_bundle(&mut symbols, bundle);
        }
    }
    symbols
}

fn append_bundle(symbols: &mut ExtractedSymbols, bundle: packages::PackageBundle) {
    symbols.extend_unique(ExtractedSymbols {
        commands: bundle.commands.to_vec(),
        environments: bundle.environments.to_vec(),
        option_keys: bundle.option_keys.to_vec(),
    });
}

fn active_probe_targets(deps: &ExtractedDeps) -> Vec<ProbeTarget> {
    let mut targets = Vec::new();
    for package in &deps.packages {
        targets.push(ProbeTarget::Package(package.clone()));
    }
    for library in &deps.tikz_libraries {
        targets.push(ProbeTarget::TikzLibrary(library.clone()));
    }
    for library in &deps.pgfplots_libraries {
        targets.push(ProbeTarget::PgfplotsLibrary(library.clone()));
    }
    targets
}

#[cfg(test)]
mod tests;
