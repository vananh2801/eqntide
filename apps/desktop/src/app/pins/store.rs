//! Bounded stable-slot storage with atomic persistence.

use eqntide::mathml::MathNode;
use serde_json::json;
use std::{fs, io::Write, path::PathBuf};

/// Ten independent formula positions and the file snapshot used for stale-write detection.
#[derive(Default)]
pub(super) struct Store {
    /// Numbered snapshots including empty positions.
    pub(super) slots: [Option<MathNode>; 10],
    /// Optional persistence destination, absent for isolated in-memory sessions.
    pub(super) path: Option<PathBuf>,
    baseline: Option<Vec<u8>>,
    blocked: bool,
}

impl Store {
    /// Loads valid entries independently while preserving invalid entries as gaps.
    pub(super) fn load(path: PathBuf) -> Result<Self, String> {
        let mut store = Self {
            path: Some(path.clone()),
            ..Self::default()
        };
        match fs::read(&path) {
            Ok(bytes) => {
                store.baseline = Some(bytes.clone());
                let result = store.decode(&bytes);
                if let Err(error) = result {
                    store.blocked = true;
                    return Err(error);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
        Ok(store)
    }

    /// Constructs a protected store when loading failed.
    pub(super) fn protected(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            blocked: true,
            ..Self::default()
        }
    }

    /// Persists before publishing so errors never alter the active collection.
    pub(super) fn commit(&mut self, slots: [Option<MathNode>; 10]) -> Result<(), String> {
        if self.blocked {
            return Err(
                "Pinned formulas file could not be loaded. Repair it before saving.".into(),
            );
        }
        if let Some(path) = &self.path {
            let current = match fs::read(path) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.to_string()),
            };
            if current != self.baseline {
                return Err(
                    "Pinned formulas changed in another window. Reopen the app before saving."
                        .into(),
                );
            }
            let entries: Vec<_> = slots
                .iter()
                .map(|entry| entry.as_ref().map(MathNode::to_xml))
                .collect();
            let bytes = serde_json::to_vec_pretty(&json!({"version":1,"slots":entries}))
                .map_err(|error| error.to_string())?;
            let parent = path.parent().ok_or("Missing pin directory")?;
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            let mut temporary =
                tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
            temporary
                .write_all(&bytes)
                .map_err(|error| error.to_string())?;
            temporary
                .as_file()
                .sync_all()
                .map_err(|error| error.to_string())?;
            temporary.persist(path).map_err(|error| error.to_string())?;
            self.baseline = Some(bytes);
        }
        self.slots = slots;
        Ok(())
    }

    fn decode(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() > 2_000_000 {
            return Err("Pinned formulas file is too large".into());
        }
        let value: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
        if value["version"] != 1 {
            return Err("Unsupported pinned formulas version".into());
        }
        let entries = value["slots"]
            .as_array()
            .ok_or("Invalid pinned formulas slots")?;
        for (index, entry) in entries.iter().take(10).enumerate() {
            let Some(source) = entry.as_str().filter(|source| source.len() <= 100_000) else {
                continue;
            };
            let Ok(math) = MathNode::parse(source) else {
                continue;
            };
            if math.tag != "math" {
                continue;
            }
            let math = normalize(math);
            if !self.slots.iter().flatten().any(|saved| saved == &math) {
                self.slots[index] = Some(math);
            }
        }
        Ok(())
    }
}

/// Canonicalizes the root wrapper and attribute order for stable cross-editor equality.
pub(super) fn normalize(mut math: MathNode) -> MathNode {
    fn sort(node: &mut MathNode) {
        node.attrs.sort();
        for child in &mut node.children {
            sort(child);
        }
    }
    if math.tag != "math" {
        math = MathNode::with_children("math", vec![math]);
    }
    math.attrs
        .retain(|(name, value)| name != "display" || value != "inline");
    while math.children.len() == 1
        && math.children[0].tag == "mrow"
        && math.children[0].attrs.is_empty()
        && math.children[0].text.is_empty()
    {
        math.children = math.children.remove(0).children;
    }
    sort(&mut math);
    math
}
