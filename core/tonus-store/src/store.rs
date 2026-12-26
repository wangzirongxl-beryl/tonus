//! Atomic fail-closed JSON persistence (temp file + fsync + atomic rename).

use crate::schema::{migrate_json_str, StoreError, TonusStateV1};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

pub fn load_state(path: &Path) -> Result<TonusStateV1, StoreError> {
    let raw = fs::read_to_string(path).map_err(|e| StoreError::Io(e.to_string()))?;
    migrate_json_str(&raw)
}

pub fn save_state_atomic(path: &Path, state: &TonusStateV1) -> Result<(), StoreError> {
    if state.schema_version != crate::schema::CURRENT_SCHEMA_VERSION {
        return Err(StoreError::SchemaUnsupported(state.schema_version));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| StoreError::Io(e.to_string()))?;
        }
    }
    let bytes = serde_json::to_vec_pretty(state).map_err(|e| StoreError::SchemaInvalid(e.to_string()))?;
    let tmp = path.with_extension("tmp");
    {
        let mut f = File::create(&tmp).map_err(|e| StoreError::Io(e.to_string()))?;
        f.write_all(&bytes).map_err(|e| StoreError::Io(e.to_string()))?;
        f.write_all(b"\n").map_err(|e| StoreError::Io(e.to_string()))?;
        f.sync_all().map_err(|e| StoreError::Io(e.to_string()))?;
    }
    fs::rename(&tmp, path).map_err(|e| StoreError::Io(e.to_string()))
}
