//! Controllers padlink has already paired.
use crate::model::protocol::Address;
use std::path::{Path, PathBuf};

/// The list of controllers padlink has paired, kept in a small JSON file.
#[derive(Debug)]
pub struct Known(PathBuf);
impl Known {
    /// A list stored at `path`; nothing is read until [`Known::load`].
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self(path)
    }

    /// The saved controllers, plus the one the original bridge cached at `legacy`.
    #[must_use]
    pub fn load(&self, legacy: &Path) -> Vec<Address> {
        let mut out: Vec<Address> = std::fs::read(&self.0)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
            .unwrap_or_default()
            .iter()
            .filter_map(|s| s.parse().ok())
            .collect();
        // Import the controller the original bridge already paired.
        if let Ok(Some(a)) = crate::model::cache::Cache::new(legacy.to_path_buf()).load()
            && !out.contains(&a)
        {
            out.push(a);
        }
        out
    }
    /// Replaces the saved list; a failure is logged, not fatal.
    pub fn save(&self, known: &[Address]) {
        let list: Vec<String> = known.iter().map(ToString::to_string).collect();
        let result = (|| {
            if let Some(parent) = self.0.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let tmp = self.0.with_extension("tmp");
            std::fs::write(&tmp, serde_json::to_vec_pretty(&list)?)?;
            std::fs::rename(&tmp, &self.0)
        })();
        if let Err(error) = result {
            tracing::warn!(%error, "could not save known controllers");
        }
    }
}
