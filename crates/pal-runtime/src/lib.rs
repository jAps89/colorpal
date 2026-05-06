mod catalog;
mod detection;
mod error;
mod execute;
mod init;
mod schema;
mod settings;

pub use catalog::{
    load_global_object_catalog, load_global_object_catalog_from_paths, save_global_object_catalog,
};
pub use detection::{
    CapabilityTier, SessionIdentity, TerminalKind, TerminalProfile, collect_env_map,
    detect_terminal_kind, detect_terminal_profile, select_capability_tier,
};
pub use error::RuntimeError;
pub use execute::{
    RuntimeAnimationConfig, RuntimeAnimationOutput, RuntimeClearAction, RuntimeCursorAction,
    RuntimeFramePlan, RuntimePlan, RuntimeRestoreAction, RuntimeRestoreRequest, execute_frame_once,
    execute_scene_frames, execute_scene_once, plan_animation_config,
    plan_frame_for_target_execution, plan_frame_once, plan_scene_for_target_execution,
    plan_scene_once, serialize_frame_once, serialize_scene_once, write_frame_once,
    write_scene_frames, write_scene_frames_preview, write_scene_once,
};
pub use init::{InitReport, ProjectPaths, SessionFile, initialize_workspace};
pub use schema::{SESSION_SCHEMA_FILE_NAME, write_runtime_schema_files};
pub use settings::{detect_current_capability_tier, load_global_settings, save_global_settings};
