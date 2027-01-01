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

use super::catalog::{ExtraVocabulary, TikzCompletionItem};
use crate::{app::App, i18n::TextKey, status::StatusMessage, Event};
use cwl::{CachedCwlFile, CwlFileEntry, CwlSnapshot};
use extract::{extract_dependencies_and_symbols, ExtractMode, ExtractedDeps, ExtractedSymbols};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tex_probe::{
    CachedProbeEntry, CwlOutcome, CwlVocabUpdate, ProbeBatchUpdate, ProbeTarget,
    TikzVocabUpdateKind,
};

#[cfg(not(test))]
use tex_probe::probe_targets;
#[cfg(test)]
use tex_probe::{probe_targets_with_generation, KpsewhichOutcome};

pub(crate) use tex_probe::TikzVocabUpdate;

const MAX_INACTIVE_PROBE_ENTRIES: usize = 32;

#[cfg(test)]
type TestProbeResolver = Arc<dyn Fn(&[String]) -> KpsewhichOutcome + Send + Sync>;
#[cfg(test)]
type TestCwlHook = Arc<dyn Fn(&Path) + Send + Sync>;

/// Cached dynamic vocabulary derived from user `.cwl` files, template, code, and TeX probes.
pub(super) struct TikzVocab {
    last_template: String,
    last_code_revision: u64,
    last_editing_template: bool,
    initialized: bool,
    active_deps: ExtractedDeps,
    template_unit: SourceUnit,
    code_unit: SourceUnit,
    generation: u64,
    #[cfg(test)]
    pub(super) merge_count: usize,
    #[cfg(test)]
    pub(super) template_extract_count: usize,
    #[cfg(test)]
    pub(super) code_extract_count: usize,
    #[cfg(test)]
    pub(super) probe_dispatch_count: usize,
    #[cfg(test)]
    pub(super) vocab_events_applied: usize,
    probes_dirty: bool,
    bundle_symbols: ExtractedSymbols,
    cwl_dir_override: Option<PathBuf>,
    cwl_cache: HashMap<PathBuf, CachedCwlFile>,
    cwl_files: Vec<CwlFileEntry>,
    cwl_symbols: ExtractedSymbols,
    cwl_loaded: bool,
    cwl_load_in_flight: bool,
    cwl_request_gen: u64,
    cwl_min_valid_gen: u64,
    cwl_applied_gen: u64,
    cwl_mutation_lock: Arc<Mutex<()>>,
    probed_cache: HashMap<ProbeTarget, CachedProbeEntry>,
    probe_active: bool,
    probe_queued: bool,
    probe_request_gen: u64,
    probe_min_valid_gen: u64,
    probe_use_seq: u64,
    max_inactive_probes: usize,
    kpsewhich_unavailable: bool,
    merged: ExtractedSymbols,
    dirty: bool,
    #[cfg(test)]
    probe_resolver: Option<TestProbeResolver>,
    #[cfg(test)]
    cwl_read_hook: Option<TestCwlHook>,
}

impl Default for TikzVocab {
    fn default() -> Self {
        Self {
            last_template: String::new(),
            last_code_revision: 0,
            last_editing_template: false,
            initialized: false,
            active_deps: ExtractedDeps::default(),
            template_unit: SourceUnit::default(),
            code_unit: SourceUnit::default(),
            generation: 0,
            #[cfg(test)]
            merge_count: 0,
            #[cfg(test)]
            template_extract_count: 0,
            #[cfg(test)]
            code_extract_count: 0,
            #[cfg(test)]
            probe_dispatch_count: 0,
            #[cfg(test)]
            vocab_events_applied: 0,
            probes_dirty: false,
            bundle_symbols: ExtractedSymbols::default(),
            cwl_dir_override: None,
            cwl_cache: HashMap::new(),
            cwl_files: Vec::new(),
            cwl_symbols: ExtractedSymbols::default(),
            cwl_loaded: false,
            cwl_load_in_flight: false,
            cwl_request_gen: 0,
            cwl_min_valid_gen: 0,
            cwl_applied_gen: 0,
            cwl_mutation_lock: Arc::new(Mutex::new(())),
            probed_cache: HashMap::new(),
            probe_active: false,
            probe_queued: false,
            probe_request_gen: 0,
            probe_min_valid_gen: 0,
            probe_use_seq: 0,
            max_inactive_probes: MAX_INACTIVE_PROBE_ENTRIES,
            kpsewhich_unavailable: false,
            merged: ExtractedSymbols::default(),
            dirty: false,
            #[cfg(test)]
            probe_resolver: None,
            #[cfg(test)]
            cwl_read_hook: None,
        }
    }
}

impl TikzVocab {
    /// Synchronizes Layer 1 and Layer 2 entries and returns uncached TeX probe targets.
    pub(super) fn sync(
        &mut self,
        template: &str,
        code: &str,
        code_revision: u64,
    ) -> Vec<ProbeTarget> {
        let template_changed = !self.initialized || self.last_template != template;
        let code_changed = !self.initialized || self.last_code_revision != code_revision;
        let mut packages_changed = false;
        if template_changed || code_changed {
            let _timer = super::metrics::Stage::start("tikz-extract");
            if template_changed {
                self.last_template.clear();
                self.last_template.push_str(template);
                self.dirty |= self.template_unit.update(template);
                #[cfg(test)]
                {
                    self.template_extract_count += 1;
                }
            }
            if code_changed {
                self.last_code_revision = code_revision;
                self.dirty |= self.code_unit.update(code);
                #[cfg(test)]
                {
                    self.code_extract_count += 1;
                }
            }
            if self.dirty || !self.initialized {
                let mut deps = self.template_unit.deps.clone();
                merge_deps(&mut deps, self.code_unit.deps.clone());
                if !self.initialized || deps != self.active_deps {
                    packages_changed = deps.packages != self.active_deps.packages;
                    self.bundle_symbols = collect_bundled_symbols(&deps);
                    self.active_deps = deps;
                    self.touch_active_probes();
                    self.evict_inactive_probes();
                    self.probes_dirty = true;
                    self.dirty = true;
                }
            }
            self.initialized = true;
        }

        if self.dirty {
            self.rebuild_merged(packages_changed);
            self.dirty = false;
        }

        if self.kpsewhich_unavailable || !std::mem::take(&mut self.probes_dirty) {
            return Vec::new();
        }

        let pending = self.uncached_active_targets();
        if pending.is_empty() {
            return Vec::new();
        }
        if self.probe_active {
            // Coalesce into one active batch and re-evaluate the latest active dependencies on completion.
            self.probe_queued = true;
            return Vec::new();
        }
        self.probe_active = true;
        self.probe_request_gen = self.probe_request_gen.wrapping_add(1);
        pending
    }

    /// Incorporates one probe batch and returns any coalesced pending dependency batch.
    fn apply_probe_batch(&mut self, batch: ProbeBatchUpdate) -> Option<(u64, Vec<ProbeTarget>)> {
        self.probe_active = false;
        if batch.generation >= self.probe_min_valid_gen {
            if batch.kpsewhich_unavailable {
                self.kpsewhich_unavailable = true;
                self.probe_queued = false;
                return None;
            }
            if !batch.timed_out {
                for (target, mut entry) in batch.entries {
                    self.probe_use_seq = self.probe_use_seq.wrapping_add(1);
                    entry.last_used = self.probe_use_seq;
                    self.probed_cache.insert(target, entry);
                }
                self.evict_inactive_probes();
                self.rebuild_merged(false);
                self.dirty = false;
            }
        }
        if !self.kpsewhich_unavailable && std::mem::take(&mut self.probe_queued) {
            self.touch_active_probes();
            let pending = self.uncached_active_targets();
            if !pending.is_empty() {
                self.probe_active = true;
                self.probe_request_gen = self.probe_request_gen.wrapping_add(1);
                return Some((self.probe_request_gen, pending));
            }
        }
        None
    }

    /// Forces immediate resynchronization after editing or resetting the figure template.
    pub(super) fn invalidate_template(&mut self) {
        self.probed_cache.retain(|_, entry| !entry.is_stale());
        self.probe_min_valid_gen = self.probe_request_gen.wrapping_add(1);
        self.cwl_loaded = false;
        self.cwl_load_in_flight = false;
        self.cwl_request_gen = self.cwl_request_gen.wrapping_add(1);
        self.cwl_min_valid_gen = self.cwl_request_gen;
        self.initialized = false;
        self.dirty = true;
    }

    /// Reloads the managed `.cwl` file list and cached completion symbols synchronously for unit fixtures.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn refresh_cwl_files(&mut self) {
        self.load_cwl_files_sync();
        self.rebuild_merged(false);
        self.dirty = false;
    }

    /// Returns the sorted list of managed `.cwl` files from the latest snapshot.
    pub(super) fn cwl_files(&self) -> &[CwlFileEntry] {
        &self.cwl_files
    }

    /// Keeps the local `.cwl` and TeX probe caches while dropping per-figure template state.
    pub(super) fn reset_for_figure(&mut self) {
        self.initialized = false;
        self.last_editing_template = false;
        self.dirty = true;
        self.active_deps = ExtractedDeps::default();
        self.template_unit = SourceUnit::default();
        self.code_unit = SourceUnit::default();
        self.bundle_symbols = ExtractedSymbols::default();
        self.merged = ExtractedSymbols::default();
        self.generation = self.generation.wrapping_add(1);
        self.probe_queued = false;
        self.evict_inactive_probes();
    }

    /// Overrides the managed CWL directory for isolated tests.
    #[cfg(test)]
    pub(super) fn set_cwl_dir(&mut self, dir: PathBuf) {
        self.cwl_dir_override = Some(dir);
        self.cwl_cache.clear();
        self.cwl_files.clear();
        self.cwl_symbols = ExtractedSymbols::default();
        self.cwl_loaded = false;
        self.cwl_load_in_flight = false;
        self.dirty = true;
    }

    /// Installs a controlled `kpsewhich` resolver for isolated worker tests.
    #[cfg(test)]
    fn set_probe_resolver(&mut self, resolver: TestProbeResolver) {
        self.probe_resolver = Some(resolver);
    }

    /// Installs a test hook invoked inside the background CWL read worker before reading disk.
    #[cfg(test)]
    fn set_cwl_read_hook(&mut self, hook: TestCwlHook) {
        self.cwl_read_hook = Some(hook);
    }

    /// Bounds the number of inactive TeX probe entries retained by LRU eviction in tests.
    #[cfg(test)]
    pub(super) fn set_max_inactive_probes(&mut self, limit: usize) {
        self.max_inactive_probes = limit;
        self.evict_inactive_probes();
    }

    /// Reports whether the given probe target is currently cached.
    #[cfg(test)]
    pub(super) fn has_cached_probe(&self, target: &ProbeTarget) -> bool {
        self.probed_cache.contains_key(target)
    }

    /// Returns the number of cached TeX probe entries across active and inactive dependencies.
    #[cfg(test)]
    pub(super) fn cached_probe_count(&self) -> usize {
        self.probed_cache.len()
    }

    /// Returns the last code revision synced into the vocabulary.
    pub(super) fn last_code_revision(&self) -> u64 {
        self.last_code_revision
    }

    /// Identifies the latest published completion snapshot.
    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    /// Returns the generation assigned to the latest dispatched probe batch.
    pub(super) fn probe_request_gen(&self) -> u64 {
        self.probe_request_gen
    }

    /// Returns the merged completion entries and loaded packages for ranking.
    pub(super) fn extra(&self) -> ExtraVocabulary<'_> {
        ExtraVocabulary {
            commands: &self.merged.commands,
            environments: &self.merged.environments,
            option_keys: &self.merged.option_keys,
            loaded_packages: &self.active_deps.packages,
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

    fn note_buffer_mode(&mut self, editing_template: bool, code_revision: u64) {
        if self.initialized && self.last_editing_template && !editing_template {
            // Leaving template mode re-scans the unchanged code buffer; keep its revision aligned.
            self.last_code_revision = code_revision;
        }
        self.last_editing_template = editing_template;
    }

    fn begin_cwl_load(
        &mut self,
        force: bool,
    ) -> Option<(u64, PathBuf, HashMap<PathBuf, CachedCwlFile>)> {
        if !force && (self.cwl_loaded || self.cwl_load_in_flight) {
            return None;
        }
        let Some(dir) = self.resolved_cwl_dir() else {
            self.cwl_loaded = true;
            self.cwl_load_in_flight = false;
            self.cwl_files.clear();
            self.cwl_symbols = ExtractedSymbols::default();
            return None;
        };
        self.cwl_request_gen = self.cwl_request_gen.wrapping_add(1);
        self.cwl_load_in_flight = true;
        Some((self.cwl_request_gen, dir, self.cwl_cache.clone()))
    }

    fn begin_cwl_mutation(&mut self) -> Result<CwlMutationWork, io::Error> {
        let dir = self.resolved_cwl_dir().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "EqnTide configuration directory is unavailable",
            )
        })?;
        self.cwl_request_gen = self.cwl_request_gen.wrapping_add(1);
        self.cwl_min_valid_gen = self.cwl_request_gen;
        Ok(CwlMutationWork {
            generation: self.cwl_request_gen,
            dir,
            cache: self.cwl_cache.clone(),
            lock: Arc::clone(&self.cwl_mutation_lock),
        })
    }

    fn apply_cwl_update(&mut self, update: CwlVocabUpdate) -> Option<CwlOutcome> {
        if update.generation >= self.cwl_request_gen {
            self.cwl_load_in_flight = false;
        }
        if update.generation < self.cwl_min_valid_gen || update.generation <= self.cwl_applied_gen {
            return None;
        }
        self.cwl_applied_gen = update.generation;
        if let Some(snapshot) = update.snapshot {
            self.apply_cwl_snapshot(snapshot);
        }
        Some(update.outcome)
    }

    fn apply_cwl_snapshot(&mut self, snapshot: CwlSnapshot) {
        self.cwl_files = snapshot.files;
        self.cwl_symbols = snapshot.symbols;
        self.cwl_cache = snapshot.cache;
        self.cwl_loaded = true;
        self.cwl_load_in_flight = false;
        self.rebuild_merged(false);
        self.dirty = false;
    }

    fn load_cwl_files_sync(&mut self) {
        self.cwl_request_gen = self.cwl_request_gen.wrapping_add(1);
        self.cwl_min_valid_gen = self.cwl_request_gen;
        self.cwl_applied_gen = self.cwl_request_gen;
        self.cwl_loaded = true;
        self.cwl_load_in_flight = false;
        if let Some(dir) = self.resolved_cwl_dir() {
            let cache = std::mem::take(&mut self.cwl_cache);
            let snapshot = cwl::load_cwl_snapshot(&dir, cache);
            self.cwl_files = snapshot.files;
            self.cwl_symbols = snapshot.symbols;
            self.cwl_cache = snapshot.cache;
        } else {
            self.cwl_files.clear();
            self.cwl_symbols = ExtractedSymbols::default();
        }
        self.dirty = true;
    }

    fn uncached_active_targets(&self) -> Vec<ProbeTarget> {
        let mut pending = Vec::new();
        for target in active_probe_targets(&self.active_deps) {
            if !target.should_skip_probe() && !self.probed_cache.contains_key(&target) {
                pending.push(target);
            }
        }
        pending
    }

    fn touch_active_probes(&mut self) {
        for target in active_probe_targets(&self.active_deps) {
            if let Some(entry) = self.probed_cache.get_mut(&target) {
                self.probe_use_seq = self.probe_use_seq.wrapping_add(1);
                entry.last_used = self.probe_use_seq;
            }
        }
    }

    fn evict_inactive_probes(&mut self) {
        let active: HashSet<ProbeTarget> = active_probe_targets(&self.active_deps)
            .into_iter()
            .collect();
        let mut inactive_count = self
            .probed_cache
            .keys()
            .filter(|target| !active.contains(*target))
            .count();
        while inactive_count > self.max_inactive_probes {
            let Some(victim) = self
                .probed_cache
                .iter()
                .filter(|(target, _)| !active.contains(*target))
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(target, _)| target.clone())
            else {
                break;
            };
            self.probed_cache.remove(&victim);
            inactive_count -= 1;
        }
    }

    fn rebuild_merged(&mut self, packages_changed: bool) {
        let _timer = super::metrics::Stage::start("tikz-merge");
        // First occurrence wins. Override only command signatures, keeping the existing
        // priority for environments and option keys.
        let mut merged = self.cwl_symbols.clone();
        let imported = std::mem::take(&mut merged.commands);
        for local in [&self.code_unit.symbols, &self.template_unit.symbols] {
            merged.extend_unique(ExtractedSymbols {
                commands: local.commands.clone(),
                ..Default::default()
            });
        }
        merged.extend_unique(ExtractedSymbols {
            commands: imported,
            ..Default::default()
        });
        merged.extend_unique(self.bundle_symbols.clone());
        for local in [&self.template_unit.symbols, &self.code_unit.symbols] {
            merged.extend_unique(ExtractedSymbols {
                environments: local.environments.clone(),
                option_keys: local.option_keys.clone(),
                ..Default::default()
            });
        }
        for target in active_probe_targets(&self.active_deps) {
            if let Some(cached) = self.probed_cache.get(&target) {
                merged.extend_unique(cached.symbols.clone());
            }
        }
        if packages_changed || self.merged != merged {
            self.generation = self.generation.wrapping_add(1);
            self.merged = merged;
        }
        #[cfg(test)]
        {
            self.merge_count += 1;
        }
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

    /// Requests an off-thread refresh of the managed `.cwl` directory snapshot.
    pub(super) fn request_tikz_cwl_refresh(&mut self) {
        self.spawn_tikz_cwl_load(true);
    }

    /// Imports user-selected `.cwl` files off the UI thread and publishes the new snapshot.
    pub(in crate::app) fn handle_tikz_cwl_paths(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let work = match self.tikz.vocab.begin_cwl_mutation() {
            Ok(work) => work,
            Err(error) => {
                let message =
                    StatusMessage::format(TextKey::TikzCwlError, &[("error", &error.to_string())]);
                self.tikz.cwl_error = Some(message.clone());
                self.tikz.set_notice(message);
                return;
            }
        };
        let sender = self.tx.clone();
        let _ = std::thread::Builder::new()
            .name("tikz-cwl-import".into())
            .spawn(move || {
                let _guard = work.lock.lock();
                let outcome = match cwl::import_cwl_files_into(&work.dir, &paths) {
                    Ok(count) => CwlOutcome::Imported(Ok(count)),
                    Err(error) => CwlOutcome::Imported(Err(error.to_string())),
                };
                let snapshot = cwl::load_cwl_snapshot(&work.dir, work.cache);
                let _ = sender.send(Event::TikzVocabLoaded(Box::new(TikzVocabUpdate::from_cwl(
                    CwlVocabUpdate {
                        generation: work.generation,
                        snapshot: Some(snapshot),
                        outcome,
                    },
                ))));
            });
    }

    /// Removes one managed `.cwl` file off the UI thread and publishes the updated snapshot.
    pub(super) fn remove_tikz_cwl_file(&mut self, path: &Path) {
        let work = match self.tikz.vocab.begin_cwl_mutation() {
            Ok(work) => work,
            Err(error) => {
                let message = StatusMessage::format(
                    TextKey::TikzCwlRemoveError,
                    &[("error", &error.to_string())],
                );
                self.tikz.cwl_error = Some(message.clone());
                self.tikz.set_notice(message);
                return;
            }
        };
        let path = path.to_path_buf();
        let sender = self.tx.clone();
        let _ = std::thread::Builder::new()
            .name("tikz-cwl-remove".into())
            .spawn(move || {
                let _guard = work.lock.lock();
                let outcome = match cwl::remove_cwl_file_in(&work.dir, &path) {
                    Ok(()) => CwlOutcome::Removed(Ok(())),
                    Err(error) => CwlOutcome::Removed(Err(error.to_string())),
                };
                let snapshot = cwl::load_cwl_snapshot(&work.dir, work.cache);
                let _ = sender.send(Event::TikzVocabLoaded(Box::new(TikzVocabUpdate::from_cwl(
                    CwlVocabUpdate {
                        generation: work.generation,
                        snapshot: Some(snapshot),
                        outcome,
                    },
                ))));
            });
    }

    /// Refreshes template/package vocabulary and dispatches any uncached TeX probes asynchronously.
    pub(super) fn sync_tikz_vocab(&mut self) {
        let editing_template = self.tikz.is_editing_template();
        self.tikz.layout.select_buffer(editing_template);
        let code_revision = if editing_template {
            self.tikz
                .vocab
                .note_buffer_mode(true, self.tikz.vocab.last_code_revision());
            self.tikz.vocab.last_code_revision()
        } else {
            let code = &self.tikz.source.code;
            self.tikz.layout.analysis(code);
            let revision = self.tikz.layout.revision();
            self.tikz.vocab.note_buffer_mode(false, revision);
            revision
        };
        self.spawn_tikz_cwl_load(false);
        let active_template = self
            .tikz
            .template_draft
            .as_deref()
            .unwrap_or(&self.tikz.source.template);
        let pending = self
            .tikz
            .vocab
            .sync(active_template, &self.tikz.source.code, code_revision);
        if !pending.is_empty() {
            let generation = self.tikz.vocab.probe_request_gen();
            self.dispatch_tikz_probes(generation, pending);
        }
    }

    /// Merges background TeX probe and `.cwl` snapshots into the active TikZ vocabulary.
    pub(in crate::app) fn handle_tikz_vocab_loaded(&mut self, update: TikzVocabUpdate) {
        #[cfg(test)]
        {
            self.tikz.vocab.vocab_events_applied += 1;
        }
        match update.kind {
            TikzVocabUpdateKind::Probes(batch) => {
                if let Some((generation, next_pending)) = self.tikz.vocab.apply_probe_batch(batch) {
                    self.dispatch_tikz_probes(generation, next_pending);
                }
            }
            TikzVocabUpdateKind::Cwl(cwl_update) => {
                let Some(outcome) = self.tikz.vocab.apply_cwl_update(cwl_update) else {
                    return;
                };
                match outcome {
                    CwlOutcome::Refreshed => {}
                    CwlOutcome::Imported(Ok(0)) => {}
                    CwlOutcome::Imported(Ok(count)) => {
                        self.tikz.cwl_error = None;
                        self.tikz.set_notice(StatusMessage::format(
                            TextKey::TikzCwlAdded,
                            &[("count", &count.to_string())],
                        ));
                    }
                    CwlOutcome::Imported(Err(error)) => {
                        let message =
                            StatusMessage::format(TextKey::TikzCwlError, &[("error", &error)]);
                        self.tikz.cwl_error = Some(message.clone());
                        self.tikz.set_notice(message);
                    }
                    CwlOutcome::Removed(Ok(())) => {
                        self.tikz.cwl_error = None;
                    }
                    CwlOutcome::Removed(Err(error)) => {
                        let message = StatusMessage::format(
                            TextKey::TikzCwlRemoveError,
                            &[("error", &error)],
                        );
                        self.tikz.cwl_error = Some(message.clone());
                        self.tikz.set_notice(message);
                    }
                }
            }
        }
    }

    fn spawn_tikz_cwl_load(&mut self, force: bool) {
        let Some((generation, dir, cache)) = self.tikz.vocab.begin_cwl_load(force) else {
            return;
        };
        let sender = self.tx.clone();
        #[cfg(test)]
        let hook = self.tikz.vocab.cwl_read_hook.clone();
        let _ = std::thread::Builder::new()
            .name("tikz-cwl-load".into())
            .spawn(move || {
                #[cfg(test)]
                if let Some(hook) = hook {
                    hook(&dir);
                }
                let snapshot = cwl::load_cwl_snapshot(&dir, cache);
                let _ = sender.send(Event::TikzVocabLoaded(Box::new(TikzVocabUpdate::from_cwl(
                    CwlVocabUpdate {
                        generation,
                        snapshot: Some(snapshot),
                        outcome: CwlOutcome::Refreshed,
                    },
                ))));
            });
    }

    fn dispatch_tikz_probes(&mut self, generation: u64, pending: Vec<ProbeTarget>) {
        if pending.is_empty() {
            return;
        }
        #[cfg(test)]
        {
            self.tikz.vocab.probe_dispatch_count += 1;
            if let Some(resolver) = self.tikz.vocab.probe_resolver.clone() {
                let sender = self.tx.clone();
                let _ = std::thread::Builder::new()
                    .name("tikz-vocab-probe".into())
                    .spawn(move || {
                        let _timer = super::metrics::Stage::start("tikz-probe");
                        let update =
                            probe_targets_with_generation(generation, pending, move |names| {
                                resolver(names)
                            });
                        let _ = sender.send(Event::TikzVocabLoaded(Box::new(update)));
                    });
            } else {
                self.tikz.vocab.probe_active = false;
            }
        }
        #[cfg(not(test))]
        {
            let sender = self.tx.clone();
            let _ = std::thread::Builder::new()
                .name("tikz-vocab-probe".into())
                .spawn(move || {
                    let _timer = super::metrics::Stage::start("tikz-probe");
                    let update = probe_targets(generation, pending);
                    let _ = sender.send(Event::TikzVocabLoaded(Box::new(update)));
                });
        }
    }
}

struct CwlMutationWork {
    generation: u64,
    dir: PathBuf,
    cache: HashMap<PathBuf, CachedCwlFile>,
    lock: Arc<Mutex<()>>,
}

#[derive(Default)]
struct SourceUnit {
    deps: ExtractedDeps,
    symbols: ExtractedSymbols,
}

impl SourceUnit {
    fn update(&mut self, text: &str) -> bool {
        let (deps, symbols) = extract_dependencies_and_symbols(text, ExtractMode::User);
        if self.deps == deps && self.symbols == symbols {
            return false;
        }
        self.deps = deps;
        self.symbols = symbols;
        true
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
    append_package_commands(&mut symbols, &deps.packages);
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

fn append_package_commands(symbols: &mut ExtractedSymbols, packages: &[String]) {
    let commands = eqntide::catalog::package_math_commands(packages)
        .into_iter()
        .map(|command| TikzCompletionItem::from_math_command(&command))
        .collect();
    symbols.extend_unique(ExtractedSymbols {
        commands,
        ..Default::default()
    });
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
