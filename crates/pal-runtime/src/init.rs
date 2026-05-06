use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use pal_core::{
    ObjectCatalog, Settings, write_json_file_pretty, write_object_catalog, write_settings,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{RuntimeError, SessionIdentity};

const SESSION_VERSION: u32 = 1;
const SETTINGS_DEFAULT_ASSET: &str =
    include_str!("../../../assets/defaults/pal.settings.default.json");
const OBJECTS_DEFAULT_ASSET: &str = include_str!("../../../assets/defaults/palettes.default.json");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub settings_file: PathBuf,
    pub objects_file: PathBuf,
    pub session_file: PathBuf,
}

impl ProjectPaths {
    pub fn from_cwd(cwd: &Path) -> Result<Self, RuntimeError> {
        let project_dirs =
            ProjectDirs::from("", "", "pal").ok_or(RuntimeError::MissingProjectDirs)?;
        Ok(Self::from_dirs(
            project_dirs.config_dir().to_path_buf(),
            project_dirs.data_dir().to_path_buf(),
            cwd,
        ))
    }

    pub fn from_dirs(config_dir: PathBuf, data_dir: PathBuf, cwd: &Path) -> Self {
        Self {
            settings_file: config_dir.join("pal.settings.json"),
            objects_file: data_dir.join("pal.objects.json"),
            session_file: cwd.join("cpal.session.json"),
            config_dir,
            data_dir,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InitReport {
    pub created: Vec<PathBuf>,
    pub skipped: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SessionFile {
    pub version: u32,
    pub project_root: String,
    pub session_identity: SessionIdentity,
}

pub fn initialize_workspace(paths: &ProjectPaths) -> Result<InitReport, RuntimeError> {
    fs::create_dir_all(&paths.config_dir).map_err(|source| RuntimeError::Persistence {
        source: pal_core::PersistenceError::CreateDir {
            path: paths.config_dir.clone(),
            source,
        },
    })?;
    fs::create_dir_all(&paths.data_dir).map_err(|source| RuntimeError::Persistence {
        source: pal_core::PersistenceError::CreateDir {
            path: paths.data_dir.clone(),
            source,
        },
    })?;

    let mut report = InitReport::default();
    let settings = load_default_settings()?;
    let object_catalog = load_default_object_catalog()?;
    write_settings_if_missing(&paths.settings_file, &settings, &mut report)?;
    write_object_catalog_if_missing(&paths.objects_file, &object_catalog, &mut report)?;

    let project_root = paths
        .session_file
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_string_lossy()
        .into_owned();
    let session = SessionFile {
        version: SESSION_VERSION,
        project_root,
        session_identity: SessionIdentity::from_current_env(),
    };
    write_session_if_missing(&paths.session_file, &session, &mut report)?;

    Ok(report)
}

fn load_default_settings() -> Result<Settings, RuntimeError> {
    let settings: Settings = serde_json::from_str(SETTINGS_DEFAULT_ASSET).map_err(|source| {
        RuntimeError::AssetDefaultParse {
            asset: "assets/defaults/pal.settings.default.json",
            source,
        }
    })?;
    settings.validate()?;
    Ok(settings)
}

fn load_default_object_catalog() -> Result<ObjectCatalog, RuntimeError> {
    serde_json::from_str(OBJECTS_DEFAULT_ASSET).map_err(|source| RuntimeError::AssetDefaultParse {
        asset: "assets/defaults/palettes.default.json",
        source,
    })
}

fn write_settings_if_missing(
    path: &Path,
    value: &Settings,
    report: &mut InitReport,
) -> Result<(), RuntimeError> {
    if path.exists() {
        report.skipped.push(path.to_path_buf());
        return Ok(());
    }

    write_settings(path, value)?;
    report.created.push(path.to_path_buf());
    Ok(())
}

fn write_object_catalog_if_missing(
    path: &Path,
    value: &ObjectCatalog,
    report: &mut InitReport,
) -> Result<(), RuntimeError> {
    if path.exists() {
        report.skipped.push(path.to_path_buf());
        return Ok(());
    }

    write_object_catalog(path, value)?;
    report.created.push(path.to_path_buf());
    Ok(())
}

fn write_session_if_missing(
    path: &Path,
    value: &SessionFile,
    report: &mut InitReport,
) -> Result<(), RuntimeError> {
    if path.exists() {
        report.skipped.push(path.to_path_buf());
        return Ok(());
    }

    write_json_file_pretty(path, value)?;
    report.created.push(path.to_path_buf());
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("colorpal-{name}-{}-{nanos}", std::process::id()))
    }

    #[test]
    fn init_creates_expected_files() {
        let root = unique_temp_dir("init");
        let config_dir = root.join("config");
        let data_dir = root.join("data");
        let cwd = root.join("project");
        fs::create_dir_all(&cwd).expect("create cwd");

        let paths = ProjectPaths::from_dirs(config_dir.clone(), data_dir.clone(), &cwd);
        let report = initialize_workspace(&paths).expect("init should succeed");

        assert!(paths.settings_file.exists());
        assert!(paths.objects_file.exists());
        assert!(paths.session_file.exists());
        assert_eq!(report.created.len(), 3);
    }

    #[test]
    fn init_writes_asset_equivalent_defaults() {
        let root = unique_temp_dir("asset-defaults");
        let config_dir = root.join("config");
        let data_dir = root.join("data");
        let cwd = root.join("project");
        fs::create_dir_all(&cwd).expect("create cwd");

        let paths = ProjectPaths::from_dirs(config_dir, data_dir, &cwd);
        initialize_workspace(&paths).expect("init should succeed");

        let written_settings = fs::read_to_string(&paths.settings_file).expect("read settings");
        let written_objects = fs::read_to_string(&paths.objects_file).expect("read objects");
        let expected_settings =
            serde_json::to_string_pretty(&load_default_settings().expect("load settings asset"))
                .expect("serialize settings asset");
        let expected_objects = serde_json::to_string_pretty(
            &load_default_object_catalog().expect("load objects asset"),
        )
        .expect("serialize objects asset");

        assert_eq!(written_settings, expected_settings);
        assert_eq!(written_objects, expected_objects);
    }

    #[test]
    fn init_seeds_minimal_playable_default_catalog() {
        let root = unique_temp_dir("playable-defaults");
        let config_dir = root.join("config");
        let data_dir = root.join("data");
        let cwd = root.join("project");
        fs::create_dir_all(&cwd).expect("create cwd");

        let paths = ProjectPaths::from_dirs(config_dir, data_dir, &cwd);
        initialize_workspace(&paths).expect("init should succeed");

        let object_catalog =
            pal_core::read_object_catalog(&paths.objects_file).expect("read object catalog");
        let text_object = object_catalog
            .text_objects
            .iter()
            .find(|text_object| text_object.name == "hello")
            .expect("default text object exists");
        let color_pack_ref = text_object
            .color_packs
            .first()
            .expect("default text object has color pack");
        let style = pal_core::resolve_color_pack_style(&object_catalog, &color_pack_ref.id)
            .expect("default color pack resolves");

        assert_eq!(object_catalog.palettes.len(), 1);
        assert_eq!(object_catalog.color_packs.len(), 1);
        assert_eq!(object_catalog.text_objects.len(), 1);
        assert!(
            object_catalog
                .randomizer_profiles
                .iter()
                .any(|profile| profile.name == "matrix")
        );
        assert_eq!(text_object.text, "Hello");
        assert_eq!(style.fg_sequence, object_catalog.palettes[0].fg_sequence);
        assert_eq!(style.bg_sequence, None);
    }

    #[test]
    fn init_skips_existing_files() {
        let root = unique_temp_dir("skip");
        let config_dir = root.join("config");
        let data_dir = root.join("data");
        let cwd = root.join("project");
        fs::create_dir_all(&config_dir).expect("create config dir");
        fs::create_dir_all(&data_dir).expect("create data dir");
        fs::create_dir_all(&cwd).expect("create cwd");

        let paths = ProjectPaths::from_dirs(config_dir.clone(), data_dir.clone(), &cwd);
        fs::write(&paths.settings_file, "{}").expect("seed settings");
        fs::write(&paths.objects_file, "{}").expect("seed objects");
        fs::write(&paths.session_file, "{}").expect("seed session");

        let report = initialize_workspace(&paths).expect("init should succeed");

        assert!(report.created.is_empty());
        assert_eq!(report.skipped.len(), 3);
    }
}
