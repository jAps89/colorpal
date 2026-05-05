use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use schemars::{JsonSchema, schema_for};
use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;

use crate::{ColorPack, GridObject, ObjectCatalog, Palette, Settings, TextObject};

pub const SETTINGS_SCHEMA_FILE_NAME: &str = "pal.settings.schema.json";
pub const OBJECT_CATALOG_SCHEMA_FILE_NAME: &str = "pal.objects.schema.json";

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("failed to create parent directory {path}")]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read {path}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse JSON from {path}")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("failed to serialize JSON for {path}")]
    Serialize {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("failed to write temporary file {temp_path} for {path}")]
    WriteTemp {
        path: PathBuf,
        temp_path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to rename {temp_path} to {path}")]
    Rename {
        path: PathBuf,
        temp_path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

pub fn read_settings(path: &Path) -> Result<Settings, PersistenceError> {
    read_json_file(path)
}

pub fn write_settings(path: &Path, settings: &Settings) -> Result<(), PersistenceError> {
    write_json_file_pretty(path, settings)
}

pub fn read_object_catalog(path: &Path) -> Result<ObjectCatalog, PersistenceError> {
    read_json_file(path)
}

pub fn write_object_catalog(
    path: &Path,
    object_catalog: &ObjectCatalog,
) -> Result<(), PersistenceError> {
    write_json_file_pretty(path, object_catalog)
}

pub fn read_palette(path: &Path) -> Result<Palette, PersistenceError> {
    read_json_file(path)
}

pub fn write_palette(path: &Path, palette: &Palette) -> Result<(), PersistenceError> {
    write_json_file_pretty(path, palette)
}

pub fn read_color_pack(path: &Path) -> Result<ColorPack, PersistenceError> {
    read_json_file(path)
}

pub fn write_color_pack(path: &Path, color_pack: &ColorPack) -> Result<(), PersistenceError> {
    write_json_file_pretty(path, color_pack)
}

pub fn read_text_object(path: &Path) -> Result<TextObject, PersistenceError> {
    read_json_file(path)
}

pub fn write_text_object(path: &Path, text_object: &TextObject) -> Result<(), PersistenceError> {
    write_json_file_pretty(path, text_object)
}

pub fn read_grid_object(path: &Path) -> Result<GridObject, PersistenceError> {
    read_json_file(path)
}

pub fn write_grid_object(path: &Path, grid_object: &GridObject) -> Result<(), PersistenceError> {
    write_json_file_pretty(path, grid_object)
}

pub fn read_json_file<T>(path: &Path) -> Result<T, PersistenceError>
where
    T: DeserializeOwned,
{
    let content = fs::read_to_string(path).map_err(|source| PersistenceError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_str(&content).map_err(|source| PersistenceError::Parse {
        path: path.to_path_buf(),
        source,
    })
}

pub fn write_json_file_pretty<T>(path: &Path, value: &T) -> Result<(), PersistenceError>
where
    T: Serialize,
{
    let content =
        serde_json::to_string_pretty(value).map_err(|source| PersistenceError::Serialize {
            path: path.to_path_buf(),
            source,
        })?;
    write_string_atomic(path, &content)
}

pub fn write_json_schema_file<T>(path: &Path) -> Result<(), PersistenceError>
where
    T: JsonSchema,
{
    let schema = schema_for!(T);
    let content =
        serde_json::to_string_pretty(&schema).map_err(|source| PersistenceError::Serialize {
            path: path.to_path_buf(),
            source,
        })?;
    write_string_atomic(path, &content)
}

pub fn write_core_schema_files(dir: &Path) -> Result<Vec<PathBuf>, PersistenceError> {
    let settings_schema_path = dir.join(SETTINGS_SCHEMA_FILE_NAME);
    let object_catalog_schema_path = dir.join(OBJECT_CATALOG_SCHEMA_FILE_NAME);

    write_json_schema_file::<Settings>(&settings_schema_path)?;
    write_json_schema_file::<ObjectCatalog>(&object_catalog_schema_path)?;

    Ok(vec![settings_schema_path, object_catalog_schema_path])
}

fn write_string_atomic(path: &Path, content: &str) -> Result<(), PersistenceError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| PersistenceError::CreateDir {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    let temp_path = temp_path_for(path);
    fs::write(&temp_path, content).map_err(|source| PersistenceError::WriteTemp {
        path: path.to_path_buf(),
        temp_path: temp_path.clone(),
        source,
    })?;
    fs::rename(&temp_path, path).map_err(|source| PersistenceError::Rename {
        path: path.to_path_buf(),
        temp_path,
        source,
    })
}

fn temp_path_for(path: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time before unix epoch")
        .as_nanos();
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("pal-json");
    path.with_file_name(format!(".{file_name}.{nanos}.tmp"))
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::ColorOrClear;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "colorpal-core-{name}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn roundtrip_settings_json() {
        let root = unique_temp_dir("settings-roundtrip");
        let path = root.join("settings.json");
        let settings = Settings::default();

        write_settings(&path, &settings).expect("write settings");
        let read_back = read_settings(&path).expect("read settings");

        assert_eq!(read_back, settings);
    }

    #[test]
    fn roundtrip_object_catalog_json() {
        let root = unique_temp_dir("object-catalog-roundtrip");
        let path = root.join("objects.json");
        let mut object_catalog = ObjectCatalog::default();
        object_catalog.palettes.push(Palette {
            id: "palette-1".to_string(),
            name: "palette".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Ansi16(3)]),
            bg_sequence: None,
        });

        write_object_catalog(&path, &object_catalog).expect("write object catalog");
        let read_back = read_object_catalog(&path).expect("read object catalog");

        assert_eq!(read_back, object_catalog);
    }

    #[test]
    fn atomic_write_creates_parent_dirs() {
        let root = unique_temp_dir("create-parent-dirs");
        let path = root.join("nested").join("dir").join("settings.json");

        write_settings(&path, &Settings::default()).expect("write settings");

        assert!(path.exists());
        assert!(path.parent().expect("parent").exists());
    }

    #[test]
    fn invalid_json_returns_structured_error() {
        let root = unique_temp_dir("invalid-json");
        let path = root.join("settings.json");
        fs::create_dir_all(&root).expect("create temp dir");
        fs::write(&path, "{ invalid").expect("write invalid json");

        let error = read_settings(&path).expect_err("expected parse error");

        match error {
            PersistenceError::Parse {
                path: error_path, ..
            } => assert_eq!(error_path, path),
            other => panic!("expected parse error, got {other:?}"),
        }
    }

    #[test]
    fn schema_generation_smoke_test() {
        let root = unique_temp_dir("schema-smoke");
        let paths = write_core_schema_files(&root).expect("write schemas");

        assert_eq!(paths.len(), 2);
        for path in paths {
            let content = fs::read_to_string(&path).expect("read schema file");
            let json: serde_json::Value =
                serde_json::from_str(&content).expect("parse schema json");
            assert!(json.get("$schema").is_some() || json.get("definitions").is_some());
        }
    }

    #[test]
    fn palette_specific_helper_roundtrip() {
        let root = unique_temp_dir("palette-roundtrip");
        let path = root.join("palette.json");
        let palette = Palette {
            id: "palette-1".to_string(),
            name: "palette".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Clear]),
            bg_sequence: None,
        };

        write_palette(&path, &palette).expect("write palette");
        let read_back = read_palette(&path).expect("read palette");

        assert_eq!(read_back.validate(), Ok(()));
        assert_eq!(read_back, palette);
    }
}
