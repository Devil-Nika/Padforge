//! View layer: what the user sees. The service writes the model's [`Status`] as JSON;
//! the tray panel in `view/tray` (Python/GTK) reads that file and shows it.
use crate::model::status::Status;
use std::path::Path;

/// Writes `status` to `path` atomically, so a reader never sees half a file. A failure
/// is logged and otherwise ignored: the status is informational.
pub fn write(path: &Path, status: &Status) {
    let result = (|| {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(status)?)?;
        std::fs::rename(&tmp, path)
    })();
    if let Err(error) = result {
        tracing::debug!(%error, "could not write status");
    }
}

/// Removes the status file, which tells the panel the service is off.
pub fn remove(path: &Path) {
    let _ = std::fs::remove_file(path);
}
