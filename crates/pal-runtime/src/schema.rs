use std::path::{Path, PathBuf};

use pal_core::{PersistenceError, write_json_schema_file};

use crate::SessionFile;

pub const SESSION_SCHEMA_FILE_NAME: &str = "cpal.session.schema.json";

pub fn write_runtime_schema_files(dir: &Path) -> Result<Vec<PathBuf>, PersistenceError> {
    let session_schema_path = dir.join(SESSION_SCHEMA_FILE_NAME);
    write_json_schema_file::<SessionFile>(&session_schema_path)?;
    Ok(vec![session_schema_path])
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "colorpal-runtime-{name}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn schema_generation_smoke_test() {
        let root = unique_temp_dir("schema-smoke");
        let paths = write_runtime_schema_files(&root).expect("write runtime schemas");

        assert_eq!(paths.len(), 1);
        let content = fs::read_to_string(&paths[0]).expect("read runtime schema");
        let json: serde_json::Value = serde_json::from_str(&content).expect("parse runtime schema");
        assert!(json.get("$schema").is_some() || json.get("definitions").is_some());
    }
}
