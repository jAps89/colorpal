use std::path::Path;

use pal_core::{Settings, read_settings, write_settings};

use crate::{
    CapabilityTier, ProjectPaths, RuntimeError, collect_env_map, detect_terminal_profile,
    select_capability_tier,
};

pub fn load_global_settings(cwd: &Path) -> Result<(ProjectPaths, Settings), RuntimeError> {
    let paths = ProjectPaths::from_cwd(cwd)?;
    let settings = read_settings(&paths.settings_file)
        .map_err(|source| RuntimeError::Persistence { source })?;
    settings.validate()?;
    Ok((paths, settings))
}

pub fn save_global_settings(paths: &ProjectPaths, settings: &Settings) -> Result<(), RuntimeError> {
    settings.validate()?;
    write_settings(&paths.settings_file, settings)
        .map_err(|source| RuntimeError::Persistence { source })
}

pub fn detect_current_capability_tier(settings: &Settings) -> CapabilityTier {
    let env_map = collect_env_map();
    let profile = detect_terminal_profile(&env_map, settings.probe_cursor_control);
    select_capability_tier(settings, &profile)
}

#[cfg(test)]
mod tests {
    use pal_core::{CapabilityTierName, Settings};

    use super::detect_current_capability_tier;

    #[test]
    fn plain_forced_tier_is_respected() {
        let settings = Settings {
            force_tier: Some(CapabilityTierName::Plain),
            ..Settings::default()
        };

        assert_eq!(
            detect_current_capability_tier(&settings),
            CapabilityTierName::Plain
        );
    }
}
