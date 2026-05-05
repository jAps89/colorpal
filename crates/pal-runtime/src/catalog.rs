use std::path::Path;

use pal_core::{ObjectCatalog, read_object_catalog, write_object_catalog};

use crate::{ProjectPaths, RuntimeError};

pub fn load_global_object_catalog(
    cwd: &Path,
) -> Result<(ProjectPaths, ObjectCatalog), RuntimeError> {
    let paths = ProjectPaths::from_cwd(cwd)?;
    let object_catalog = read_object_catalog(&paths.objects_file)
        .map_err(|source| RuntimeError::Persistence { source })?;
    Ok((paths, object_catalog))
}

pub fn save_global_object_catalog(
    paths: &ProjectPaths,
    object_catalog: &ObjectCatalog,
) -> Result<(), RuntimeError> {
    write_object_catalog(&paths.objects_file, object_catalog)
        .map_err(|source| RuntimeError::Persistence { source })
}

pub fn load_global_object_catalog_from_paths(
    paths: &ProjectPaths,
) -> Result<ObjectCatalog, RuntimeError> {
    read_object_catalog(&paths.objects_file).map_err(|source| RuntimeError::Persistence { source })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use pal_core::{ObjectCatalog, write_object_catalog};

    use super::*;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "colorpal-runtime-catalog-{name}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn loads_global_object_catalog_from_paths() {
        let root = unique_temp_dir("load");
        let paths = ProjectPaths::from_dirs(root.join("config"), root.join("data"), &root);
        let object_catalog = ObjectCatalog::default();

        write_object_catalog(&paths.objects_file, &object_catalog).expect("write object catalog");
        let loaded =
            load_global_object_catalog_from_paths(&paths).expect("load object catalog from paths");

        assert_eq!(loaded, object_catalog);
    }
}
