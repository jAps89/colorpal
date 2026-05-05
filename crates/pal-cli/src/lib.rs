use anyhow::{Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use pal_core::{
    CapabilityTierName, MacroTable, MaterializationOptions, PlaceholderValue,
    PlaceholderValueTable, RenderTarget, ResolvedColorPackStyle, RestoreMode, Settings, TextObject,
    ValidationError, delete_color_pack, delete_palette, delete_text_object, get_color_pack,
    get_palette, get_text_object, list_color_pack_names, list_palette_names,
    list_text_object_names, materialize_replacements, parse_color_sequence, parse_v0,
    read_settings, resolve_color_pack_style, save_color_pack, save_palette, save_text_object,
    write_settings,
};
use pal_render::{
    RenderPlacement, RenderScene, TextFrameSpec, compose_materialized_scene, compose_text_scene,
};
use pal_runtime::{
    ProjectPaths, detect_current_capability_tier, initialize_workspace, load_global_object_catalog,
    load_global_settings, save_global_object_catalog, save_global_settings, serialize_scene_once,
};
use pal_wizard::{direct_jump_tags, root_entries};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, ExitStatus};
use std::{env, fs};
use thiserror::Error;

#[derive(Debug, Parser)]
#[command(name = "pal", about = "Linux-first ANSI terminal effects engine")]
pub struct Cli {
    #[arg(short = 'l', global = true)]
    pub list_tags: bool,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Init,
    Settings {
        #[command(subcommand)]
        command: SettingsCommand,
    },
    Palette {
        #[command(subcommand)]
        command: PaletteCommand,
    },
    Colorpack {
        #[command(subcommand)]
        command: ColorPackCommand,
    },
    Text {
        #[command(subcommand)]
        command: TextCommand,
    },
    Play {
        #[arg(value_name = "TEXT_OBJECT_NAME")]
        name: Option<String>,
        #[arg(long = "text")]
        text: Option<String>,
        #[arg(long = "colorpack", requires = "text")]
        colorpack: Option<String>,
        #[arg(long = "no-cycle", default_value_t = false)]
        no_cycle: bool,
    },
    Prompt {
        #[command(subcommand)]
        command: PromptCommand,
    },
    Wizard {
        mode: WizardMode,
    },
    Debug {
        #[command(subcommand)]
        command: DebugCommand,
    },
}

#[derive(Debug, Clone, Subcommand)]
pub enum PaletteCommand {
    List,
    Get {
        name: String,
    },
    Save {
        name: String,
        #[arg(long = "fg", num_args = 1..)]
        fg: Vec<String>,
        #[arg(long = "bg", num_args = 1..)]
        bg: Vec<String>,
    },
    Delete {
        name: String,
    },
}

#[derive(Debug, Clone, Subcommand)]
pub enum ColorPackCommand {
    List,
    Get {
        name: String,
    },
    Save {
        name: String,
        #[arg(long = "fg-palette")]
        fg_palette: Option<String>,
        #[arg(long = "bg-palette")]
        bg_palette: Option<String>,
    },
    Delete {
        name: String,
    },
}

#[derive(Debug, Clone, Subcommand)]
pub enum TextCommand {
    List,
    Get {
        name: String,
    },
    Save {
        name: String,
        #[arg(long = "text")]
        text: String,
        #[arg(long = "colorpack")]
        colorpack: String,
    },
    Delete {
        name: String,
    },
}

#[derive(Debug, Clone, Subcommand)]
pub enum SettingsCommand {
    Get { key: Option<String> },
    Set { key: String, value: String },
    Edit,
}

#[derive(Debug, Clone, Copy, Subcommand)]
pub enum PromptCommand {
    Enable,
    Disable,
    Status,
}

#[derive(Debug, Clone, Copy, Subcommand)]
pub enum DebugCommand {
    Overlay { state: ToggleState },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ToggleState {
    On,
    Off,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum WizardMode {
    Colors,
    Text,
    Effects,
    Grid,
}

#[derive(Debug, Error)]
enum SettingsCommandError {
    #[error("unknown settings key `{key}`")]
    UnknownKey { key: String },
    #[error("invalid value `{value}` for settings key `{key}`; expected {expected}")]
    InvalidValue {
        key: String,
        value: String,
        expected: &'static str,
    },
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error("failed to serialize settings key `{key}`")]
    SerializeValue {
        key: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("failed to launch editor shell")]
    LaunchEditor {
        #[source]
        source: std::io::Error,
    },
    #[error("editor `{editor}` exited with status {status}")]
    EditorFailed { editor: String, status: ExitStatus },
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    if !cli.list_tags && cli.command.is_none() {
        let stdin = io::stdin();
        let stdout = io::stdout();
        return run_root_wizard_session(stdin.lock(), stdout.lock());
    }

    let lines = run_with(cli)?;
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

pub fn run_with(cli: Cli) -> Result<Vec<String>> {
    let cwd = std::env::current_dir()?;
    run_with_in(cli, &cwd)
}

fn run_with_in(cli: Cli, cwd: &std::path::Path) -> Result<Vec<String>> {
    if cli.list_tags {
        return Ok(direct_jump_tags()
            .iter()
            .map(|tag| (*tag).to_string())
            .collect());
    }

    match cli.command {
        Some(Command::Init) => run_init(cwd),
        Some(Command::Settings { command }) => run_settings_command(command, cwd),
        Some(Command::Palette { command }) => run_palette_command(command, cwd),
        Some(Command::Colorpack { command }) => run_color_pack_command(command, cwd),
        Some(Command::Text { command }) => run_text_command(command, cwd),
        Some(Command::Play {
            name,
            text,
            colorpack,
            no_cycle,
        }) => run_play_command(
            name.as_deref(),
            text.as_deref(),
            colorpack.as_deref(),
            no_cycle,
            cwd,
        ),
        Some(Command::Prompt { command }) => {
            Ok(vec![format!("prompt {:?} is not implemented yet", command)])
        }
        Some(Command::Wizard { mode }) => {
            Ok(vec![format!("wizard {:?} is not implemented yet", mode)])
        }
        Some(Command::Debug { command }) => {
            Ok(vec![format!("debug {:?} is not implemented yet", command)])
        }
        None => Ok(root_entries()
            .iter()
            .enumerate()
            .map(|(index, entry)| format!("{}. {}", index + 1, entry.label))
            .collect()),
    }
}

fn run_init(cwd: &std::path::Path) -> Result<Vec<String>> {
    let paths = ProjectPaths::from_cwd(&cwd)?;
    let report = initialize_workspace(&paths)?;

    Ok(report
        .created
        .iter()
        .map(|path| format!("created {}", path.display()))
        .chain(
            report
                .skipped
                .iter()
                .map(|path| format!("kept {}", path.display())),
        )
        .collect())
}

fn run_root_wizard_session<R: BufRead, W: Write>(mut input: R, mut output: W) -> Result<()> {
    write_root_menu(&mut output)?;

    let mut line = String::new();
    loop {
        line.clear();
        let bytes_read = input.read_line(&mut line)?;
        if bytes_read == 0 {
            return Ok(());
        }

        match interpret_root_wizard_input(&line) {
            RootWizardAction::Exit => return Ok(()),
            RootWizardAction::Hint(hint) => {
                writeln!(output, "{hint}")?;
                write_root_menu(&mut output)?;
            }
            RootWizardAction::Invalid => {
                writeln!(output, "Invalid input")?;
                write_root_menu(&mut output)?;
            }
        }
    }
}

fn write_root_menu<W: Write>(output: &mut W) -> io::Result<()> {
    for (index, entry) in root_entries().iter().enumerate() {
        writeln!(output, "{}. {}", index + 1, entry.label)?;
    }
    output.flush()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RootWizardAction {
    Hint(&'static str),
    Exit,
    Invalid,
}

fn interpret_root_wizard_input(input: &str) -> RootWizardAction {
    match input.trim() {
        "1" => RootWizardAction::Hint("Use: pal palette save ..."),
        "2" => RootWizardAction::Hint("Use: pal colorpack save ..."),
        "3" => RootWizardAction::Hint("TextObject wizard not implemented yet"),
        "4" => RootWizardAction::Hint("GridObject wizard not implemented yet"),
        "5" => RootWizardAction::Hint("Use: pal play --text ... --colorpack ..."),
        "6" => RootWizardAction::Hint("Use: pal settings get|set|edit"),
        "q" | "\u{1b}" => RootWizardAction::Exit,
        _ => RootWizardAction::Invalid,
    }
}

fn run_settings_command(command: SettingsCommand, cwd: &Path) -> Result<Vec<String>> {
    match command {
        SettingsCommand::Get { key } => run_settings_get_command(key.as_deref(), cwd),
        SettingsCommand::Set { key, value } => run_settings_set_command(&key, &value, cwd),
        SettingsCommand::Edit => run_settings_edit_command(cwd),
    }
}

fn run_settings_get_command(key: Option<&str>, cwd: &Path) -> Result<Vec<String>> {
    let (_, settings) = load_global_settings(cwd)?;

    match key {
        Some(key) => Ok(vec![render_setting_value(&settings, key)?]),
        None => Ok(vec![serde_json::to_string_pretty(&settings)?]),
    }
}

fn run_settings_set_command(key: &str, value: &str, cwd: &Path) -> Result<Vec<String>> {
    let (paths, mut settings) = load_global_settings(cwd)?;
    apply_setting_value(&mut settings, key, value)?;
    save_global_settings(&paths, &settings)?;

    Ok(vec![format!("saved setting {key}")])
}

fn run_settings_edit_command(cwd: &Path) -> Result<Vec<String>> {
    let (paths, settings) = load_global_settings(cwd)?;
    let temp_path = edit_temp_path(&paths.settings_file);
    write_settings(&temp_path, &settings)?;

    let result = (|| -> Result<Vec<String>> {
        let editor = selected_editor();
        let status = ProcessCommand::new("sh")
            .arg("-c")
            .arg("$EDITOR \"$1\"")
            .arg("pal-settings-edit")
            .arg(&temp_path)
            .env("EDITOR", &editor)
            .status()
            .map_err(|source| SettingsCommandError::LaunchEditor { source })?;

        if !status.success() {
            return Err(SettingsCommandError::EditorFailed { editor, status }.into());
        }

        let edited_settings = read_settings(&temp_path)?;
        edited_settings.validate()?;
        save_global_settings(&paths, &edited_settings)?;

        Ok(vec![format!(
            "saved settings {}",
            paths.settings_file.display()
        )])
    })();

    let _ = fs::remove_file(&temp_path);
    result
}

fn render_setting_value(settings: &Settings, key: &str) -> Result<String, SettingsCommandError> {
    let value = match key {
        "max_fps" => serde_json::to_value(settings.max_fps),
        "animation_enabled" => serde_json::to_value(settings.animation_enabled),
        "force_tier" => serde_json::to_value(&settings.force_tier),
        "restore_mode" => serde_json::to_value(&settings.restore_mode),
        "probe_cursor_control" => serde_json::to_value(settings.probe_cursor_control),
        "numeric_fallback_always" => serde_json::to_value(settings.numeric_fallback_always),
        "vs_safeguard" => serde_json::to_value(settings.vs_safeguard),
        "debug_overlay" => serde_json::to_value(settings.debug_overlay),
        _ => {
            return Err(SettingsCommandError::UnknownKey {
                key: key.to_string(),
            });
        }
    }
    .map_err(|source| SettingsCommandError::SerializeValue {
        key: key.to_string(),
        source,
    })?;

    serde_json::to_string(&value).map_err(|source| SettingsCommandError::SerializeValue {
        key: key.to_string(),
        source,
    })
}

fn apply_setting_value(
    settings: &mut Settings,
    key: &str,
    value: &str,
) -> Result<(), SettingsCommandError> {
    match key {
        "max_fps" => {
            settings.max_fps =
                value
                    .parse::<u16>()
                    .map_err(|_| SettingsCommandError::InvalidValue {
                        key: key.to_string(),
                        value: value.to_string(),
                        expected: "a positive integer greater than 0",
                    })?;
        }
        "animation_enabled" => settings.animation_enabled = parse_bool_setting(key, value)?,
        "force_tier" => {
            settings.force_tier =
                parse_force_tier(value).map_err(|expected| SettingsCommandError::InvalidValue {
                    key: key.to_string(),
                    value: value.to_string(),
                    expected,
                })?
        }
        "restore_mode" => {
            settings.restore_mode = parse_restore_mode(value).map_err(|expected| {
                SettingsCommandError::InvalidValue {
                    key: key.to_string(),
                    value: value.to_string(),
                    expected,
                }
            })?
        }
        "probe_cursor_control" => settings.probe_cursor_control = parse_bool_setting(key, value)?,
        "numeric_fallback_always" => {
            settings.numeric_fallback_always = parse_bool_setting(key, value)?;
        }
        "vs_safeguard" => settings.vs_safeguard = parse_bool_setting(key, value)?,
        "debug_overlay" => settings.debug_overlay = parse_bool_setting(key, value)?,
        _ => {
            return Err(SettingsCommandError::UnknownKey {
                key: key.to_string(),
            });
        }
    }

    settings.validate()?;
    Ok(())
}

fn parse_bool_setting(key: &str, value: &str) -> Result<bool, SettingsCommandError> {
    match value {
        "true" | "on" | "1" => Ok(true),
        "false" | "off" | "0" => Ok(false),
        _ => Err(SettingsCommandError::InvalidValue {
            key: key.to_string(),
            value: value.to_string(),
            expected: "true|false|on|off|1|0",
        }),
    }
}

fn parse_force_tier(value: &str) -> Result<Option<CapabilityTierName>, &'static str> {
    match value {
        "none" | "null" => Ok(None),
        "full" => Ok(Some(CapabilityTierName::Full)),
        "safe" => Ok(Some(CapabilityTierName::Safe)),
        "static" => Ok(Some(CapabilityTierName::Static)),
        "plain" => Ok(Some(CapabilityTierName::Plain)),
        _ => Err("one of: none, null, full, safe, static, plain"),
    }
}

fn parse_restore_mode(value: &str) -> Result<RestoreMode, &'static str> {
    match value {
        "none" => Ok(RestoreMode::None),
        "restore_last_pal_drawn" => Ok(RestoreMode::RestoreLastPalDrawn),
        "attempt_buffer_capture" => Ok(RestoreMode::AttemptBufferCapture),
        _ => Err("one of: none, restore_last_pal_drawn, attempt_buffer_capture"),
    }
}

fn selected_editor() -> String {
    env::var("EDITOR")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "nano".to_string())
}

fn edit_temp_path(settings_path: &Path) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system time before unix epoch")
        .as_nanos();
    let file_name = settings_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("pal.settings.json");

    settings_path.with_file_name(format!(".{file_name}.{nanos}.edit"))
}

fn run_palette_command(command: PaletteCommand, cwd: &Path) -> Result<Vec<String>> {
    let (paths, mut object_catalog) = load_global_object_catalog(cwd)?;

    match command {
        PaletteCommand::List => Ok(list_palette_names(&object_catalog)),
        PaletteCommand::Get { name } => Ok(vec![serde_json::to_string_pretty(get_palette(
            &object_catalog,
            &name,
        )?)?]),
        PaletteCommand::Save { name, fg, bg } => {
            let fg_sequence = if fg.is_empty() {
                None
            } else {
                Some(parse_color_sequence(&fg)?)
            };
            let bg_sequence = if bg.is_empty() {
                None
            } else {
                Some(parse_color_sequence(&bg)?)
            };

            save_palette(&mut object_catalog, &name, fg_sequence, bg_sequence)?;
            save_global_object_catalog(&paths, &object_catalog)?;
            Ok(vec![format!("saved palette {name}")])
        }
        PaletteCommand::Delete { name } => {
            delete_palette(&mut object_catalog, &name)?;
            save_global_object_catalog(&paths, &object_catalog)?;
            Ok(vec![format!("deleted palette {name}")])
        }
    }
}

fn run_color_pack_command(command: ColorPackCommand, cwd: &Path) -> Result<Vec<String>> {
    let (paths, mut object_catalog) = load_global_object_catalog(cwd)?;

    match command {
        ColorPackCommand::List => Ok(list_color_pack_names(&object_catalog)),
        ColorPackCommand::Get { name } => Ok(vec![serde_json::to_string_pretty(get_color_pack(
            &object_catalog,
            &name,
        )?)?]),
        ColorPackCommand::Save {
            name,
            fg_palette,
            bg_palette,
        } => {
            save_color_pack(
                &mut object_catalog,
                &name,
                fg_palette.as_deref(),
                bg_palette.as_deref(),
            )?;
            save_global_object_catalog(&paths, &object_catalog)?;
            Ok(vec![format!("saved colorpack {name}")])
        }
        ColorPackCommand::Delete { name } => {
            delete_color_pack(&mut object_catalog, &name)?;
            save_global_object_catalog(&paths, &object_catalog)?;
            Ok(vec![format!("deleted colorpack {name}")])
        }
    }
}

fn run_text_command(command: TextCommand, cwd: &Path) -> Result<Vec<String>> {
    let (paths, mut object_catalog) = load_global_object_catalog(cwd)?;

    match command {
        TextCommand::List => Ok(list_text_object_names(&object_catalog)),
        TextCommand::Get { name } => Ok(vec![serde_json::to_string_pretty(get_text_object(
            &object_catalog,
            &name,
        )?)?]),
        TextCommand::Save {
            name,
            text,
            colorpack,
        } => {
            save_text_object(
                &mut object_catalog,
                minimal_text_object(&name, &text, &colorpack),
            )?;
            save_global_object_catalog(&paths, &object_catalog)?;
            Ok(vec![format!("saved text object {name}")])
        }
        TextCommand::Delete { name } => {
            delete_text_object(&mut object_catalog, &name)?;
            save_global_object_catalog(&paths, &object_catalog)?;
            Ok(vec![format!("deleted text object {name}")])
        }
    }
}

fn run_play_command(
    name: Option<&str>,
    text: Option<&str>,
    colorpack: Option<&str>,
    no_cycle: bool,
    cwd: &Path,
) -> Result<Vec<String>> {
    let (_, settings) = load_global_settings(cwd)?;
    let tier = detect_current_capability_tier(&settings);
    let cycle_sequences = !no_cycle;
    let (_, object_catalog) = load_global_object_catalog(cwd)?;

    let scene = match (name, text, colorpack) {
        (Some(name), None, None) => {
            build_text_object_scene(name, &object_catalog, tier, cycle_sequences)?
        }
        (None, Some(text), Some(colorpack)) => {
            let style = resolve_color_pack_style(&object_catalog, colorpack)?;
            build_play_scene(text, &style, tier, cycle_sequences)
        }
        (Some(_), Some(_), _) | (Some(_), _, Some(_)) => {
            bail!(
                "use either `pal play <textobject-name>` or `pal play --text <text> --colorpack <name>`"
            )
        }
        _ => bail!(
            "`pal play` requires either a text object name or both `--text` and `--colorpack`"
        ),
    };

    Ok(vec![serialize_scene_once(&scene)])
}

fn build_play_scene(
    text: &str,
    style: &ResolvedColorPackStyle,
    tier: CapabilityTierName,
    cycle_sequences: bool,
) -> RenderScene {
    let placement = RenderPlacement::from(&RenderTarget::default());
    let macros = MacroTable::new();
    let replacements = PlaceholderValueTable::new();

    if let Ok(document) = parse_v0(text, &pal_core::ParserOptions::new(&macros)) {
        let materialized =
            materialize_replacements(&document, &replacements, &MaterializationOptions::default());
        if materialized.output_lines.join("\n") == text {
            return compose_materialized_scene(
                &materialized,
                placement,
                tier,
                style.fg_sequence.clone(),
                style.bg_sequence.clone(),
                cycle_sequences,
            );
        }
    }

    compose_text_scene(&TextFrameSpec {
        text: text.to_string(),
        fg_sequence: style.fg_sequence.clone(),
        bg_sequence: style.bg_sequence.clone(),
        tier,
        cycle_sequences,
        placement,
        overflow_applications: Vec::new(),
    })
}

fn build_text_object_scene(
    name: &str,
    object_catalog: &pal_core::ObjectCatalog,
    tier: CapabilityTierName,
    cycle_sequences: bool,
) -> Result<RenderScene> {
    let text_object = get_text_object(object_catalog, name)?;
    let style = resolve_text_object_style(object_catalog, text_object)?;
    let placement = text_object
        .run_spec
        .as_ref()
        .map(RenderPlacement::from_run_spec)
        .unwrap_or_else(|| RenderPlacement::from(&RenderTarget::default()));
    let macros = MacroTable::new();
    let replacements = text_object_placeholder_values(text_object);
    let document = parse_v0(&text_object.text, &pal_core::ParserOptions::new(&macros))?;
    let materialized = materialize_replacements(
        &document,
        &replacements,
        &MaterializationOptions {
            overflow_mode: text_object.overflow_policy.clone(),
            ..MaterializationOptions::default()
        },
    );

    // Advanced object orchestration is intentionally ignored in this v0 path:
    // multiple color packs beyond the first, selection policy, grid bindings/subtrees,
    // actions, spawn rules, and animation semantics are preserved in persistence
    // but not executed by one-shot play yet.
    Ok(compose_materialized_scene(
        &materialized,
        placement,
        tier,
        style.fg_sequence,
        style.bg_sequence,
        cycle_sequences,
    ))
}

fn resolve_text_object_style(
    object_catalog: &pal_core::ObjectCatalog,
    text_object: &TextObject,
) -> Result<ResolvedColorPackStyle> {
    let Some(color_pack_ref) = text_object.color_packs.first() else {
        bail!(
            "text object `{}` has no color pack references",
            text_object.name
        );
    };

    Ok(resolve_color_pack_style(
        object_catalog,
        &color_pack_ref.id,
    )?)
}

fn text_object_placeholder_values(text_object: &TextObject) -> PlaceholderValueTable {
    text_object
        .refs
        .iter()
        .map(|binding| {
            (
                binding.key.clone(),
                PlaceholderValue::from(binding.value.clone()),
            )
        })
        .collect()
}

fn minimal_text_object(name: &str, text: &str, colorpack_ref: &str) -> TextObject {
    TextObject {
        id: name.to_string(),
        name: name.to_string(),
        text: text.to_string(),
        refs: Vec::new(),
        scopes: Vec::new(),
        color_packs: vec![pal_core::ColorPackRef {
            id: colorpack_ref.to_string(),
        }],
        color_pack_selection_policy: pal_core::ColorPackSelectionPolicy::Static,
        grid_bindings: Vec::new(),
        grid_subtrees: Vec::new(),
        overflow_policy: pal_core::OverflowMode::Clip,
        render_policy: pal_core::RenderPolicy::default(),
        run_spec: None,
        spawn_rules: Vec::new(),
        actions: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};
    use std::time::{SystemTime, UNIX_EPOCH};

    use clap::Parser;
    use pal_core::{
        Action, ActionKind, CapabilityTierName, ColorOrClear, ColorPack, ColorPackRef,
        ColorPackSelectionPolicy, Easing, InterruptPolicy, OverflowMode, Palette, PromptPlacement,
        RenderPolicy, RenderTarget, RepresentationRequirement, ResolvedColorPackStyle, RestoreMode,
        RunSpec, ScopeBinding, Settings, SpawnRule, TextObject, read_object_catalog, read_settings,
        write_object_catalog, write_settings,
    };

    use super::{
        Cli, Command, PaletteCommand, RootWizardAction, TextCommand, build_play_scene,
        interpret_root_wizard_input, run_root_wizard_session, run_with_in,
    };
    use pal_render::{StaticRenderSpec, render_static_text};
    use pal_runtime::{ProjectPaths, initialize_workspace, serialize_scene_once};

    fn env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn unique_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "colorpal-cli-{name}-{}-{nanos}",
            std::process::id()
        ))
    }

    fn with_test_env<T>(name: &str, test: impl FnOnce(&Path) -> T) -> T {
        let _guard = env_lock()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let root = unique_temp_dir(name);
        let cwd = root.join("project");
        let xdg_config_home = root.join("xdg-config");
        let xdg_data_home = root.join("xdg-data");
        std::fs::create_dir_all(&cwd).expect("create cwd");
        std::fs::create_dir_all(&xdg_config_home).expect("create config");
        std::fs::create_dir_all(&xdg_data_home).expect("create data");

        let old_config = std::env::var_os("XDG_CONFIG_HOME");
        let old_data = std::env::var_os("XDG_DATA_HOME");
        unsafe {
            std::env::set_var("XDG_CONFIG_HOME", &xdg_config_home);
            std::env::set_var("XDG_DATA_HOME", &xdg_data_home);
        }

        let paths = ProjectPaths::from_cwd(&cwd).expect("paths");
        initialize_workspace(&paths).expect("init workspace");

        let result = test(&cwd);

        unsafe {
            match old_config {
                Some(value) => std::env::set_var("XDG_CONFIG_HOME", value),
                None => std::env::remove_var("XDG_CONFIG_HOME"),
            }
            match old_data {
                Some(value) => std::env::set_var("XDG_DATA_HOME", value),
                None => std::env::remove_var("XDG_DATA_HOME"),
            }
        }

        result
    }

    fn run_args(args: &[&str], cwd: &Path) -> anyhow::Result<Vec<String>> {
        let cli = Cli::try_parse_from(args).expect("cli should parse");
        run_with_in(cli, cwd)
    }

    fn test_style(fg_sequence: Option<Vec<ColorOrClear>>) -> ResolvedColorPackStyle {
        ResolvedColorPackStyle {
            fg_sequence,
            bg_sequence: None,
        }
    }

    fn write_test_editor_script(path: &Path, contents: &str) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            std::fs::write(path, contents).expect("write editor script");
            let mut permissions = std::fs::metadata(path)
                .expect("editor metadata")
                .permissions();
            permissions.set_mode(0o755);
            std::fs::set_permissions(path, permissions).expect("set editor permissions");
        }
    }

    fn persist_text_object(cwd: &Path, text_object: TextObject) {
        let paths = ProjectPaths::from_cwd(cwd).expect("paths");
        let mut object_catalog =
            read_object_catalog(&paths.objects_file).expect("read object catalog");
        object_catalog.text_objects.push(text_object);
        write_object_catalog(&paths.objects_file, &object_catalog).expect("write object catalog");
    }

    fn minimal_text_object(name: &str, text: &str, colorpack_ref: &str) -> TextObject {
        TextObject {
            id: name.to_string(),
            name: name.to_string(),
            text: text.to_string(),
            refs: Vec::new(),
            scopes: Vec::new(),
            color_packs: vec![ColorPackRef {
                id: colorpack_ref.to_string(),
            }],
            color_pack_selection_policy: ColorPackSelectionPolicy::Static,
            grid_bindings: Vec::new(),
            grid_subtrees: Vec::new(),
            overflow_policy: OverflowMode::Clip,
            render_policy: RenderPolicy::default(),
            run_spec: None,
            spawn_rules: Vec::new(),
            actions: Vec::new(),
        }
    }

    #[test]
    fn parses_init_command() {
        let cli = Cli::try_parse_from(["pal", "init"]).expect("cli should parse");

        assert!(matches!(cli.command, Some(Command::Init)));
    }

    #[test]
    fn parses_palette_list_command() {
        let cli = Cli::try_parse_from(["pal", "palette", "list"]).expect("cli should parse");

        assert!(matches!(
            cli.command,
            Some(Command::Palette {
                command: PaletteCommand::List
            })
        ));
    }

    #[test]
    fn parses_text_list_command() {
        let cli = Cli::try_parse_from(["pal", "text", "list"]).expect("cli should parse");

        assert!(matches!(
            cli.command,
            Some(Command::Text {
                command: TextCommand::List
            })
        ));
    }

    #[test]
    fn parses_list_tag_flag() {
        let cli = Cli::try_parse_from(["pal", "-l"]).expect("cli should parse");

        assert!(cli.list_tags);
    }

    #[test]
    fn root_wizard_menu_contains_expected_entries() {
        let mut output = Vec::new();
        run_root_wizard_session(std::io::Cursor::new("q\n"), &mut output)
            .expect("root wizard should exit cleanly");

        let rendered = String::from_utf8(output).expect("utf8 output");
        assert!(rendered.contains("1. Create Palette"));
        assert!(rendered.contains("2. Create ColorPack"));
        assert!(rendered.contains("3. Create TextObject"));
        assert!(rendered.contains("4. Create GridObject"));
        assert!(rendered.contains("5. Play Object"));
        assert!(rendered.contains("6. Settings"));
    }

    #[test]
    fn root_wizard_valid_selection_returns_expected_hint() {
        let mut output = Vec::new();
        run_root_wizard_session(std::io::Cursor::new("1\nq\n"), &mut output)
            .expect("root wizard should exit cleanly");

        let rendered = String::from_utf8(output).expect("utf8 output");
        assert!(rendered.contains("Use: pal palette save ..."));
    }

    #[test]
    fn root_wizard_invalid_selection_shows_invalid_message() {
        let mut output = Vec::new();
        run_root_wizard_session(std::io::Cursor::new("x\nq\n"), &mut output)
            .expect("root wizard should exit cleanly");

        let rendered = String::from_utf8(output).expect("utf8 output");
        assert!(rendered.contains("Invalid input"));
    }

    #[test]
    fn root_wizard_q_exits_cleanly() {
        assert_eq!(interpret_root_wizard_input("q\n"), RootWizardAction::Exit);

        let mut output = Vec::new();
        run_root_wizard_session(std::io::Cursor::new("q\n"), &mut output)
            .expect("root wizard should exit cleanly");
    }

    #[test]
    fn settings_get_returns_pretty_json() {
        with_test_env("settings-get", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let expected = Settings {
                max_fps: 48,
                force_tier: Some(CapabilityTierName::Safe),
                restore_mode: RestoreMode::AttemptBufferCapture,
                vs_safeguard: true,
                debug_overlay: true,
                ..Settings::default()
            };
            write_settings(&paths.settings_file, &expected).expect("write settings");

            let output = run_args(&["pal", "settings", "get"], cwd).expect("settings get");
            let parsed: Settings = serde_json::from_str(&output[0]).expect("parse settings json");

            assert_eq!(parsed, expected);
            assert!(output[0].contains("\"restore_mode\": \"attempt_buffer_capture\""));
        });
    }

    #[test]
    fn settings_get_key_returns_only_the_value() {
        with_test_env("settings-get-key", |cwd| {
            let output = run_args(&["pal", "settings", "get", "debug_overlay"], cwd)
                .expect("settings get key");

            assert_eq!(output, vec!["false"]);
        });
    }

    #[test]
    fn settings_set_updates_and_roundtrips_json() {
        with_test_env("settings-set", |cwd| {
            run_args(&["pal", "settings", "set", "max_fps", "60"], cwd).expect("set max_fps");
            run_args(&["pal", "settings", "set", "force_tier", "plain"], cwd)
                .expect("set force_tier");
            run_args(
                &[
                    "pal",
                    "settings",
                    "set",
                    "restore_mode",
                    "attempt_buffer_capture",
                ],
                cwd,
            )
            .expect("set restore_mode");
            run_args(&["pal", "settings", "set", "vs_safeguard", "true"], cwd)
                .expect("set vs_safeguard");
            run_args(&["pal", "settings", "set", "debug_overlay", "on"], cwd)
                .expect("set debug_overlay");

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let saved = read_settings(&paths.settings_file).expect("read settings");
            assert_eq!(saved.max_fps, 60);
            assert_eq!(saved.force_tier, Some(CapabilityTierName::Plain));
            assert_eq!(saved.restore_mode, RestoreMode::AttemptBufferCapture);
            assert!(saved.vs_safeguard);
            assert!(saved.debug_overlay);

            let output = run_args(&["pal", "settings", "get"], cwd).expect("settings get");
            let parsed: Settings = serde_json::from_str(&output[0]).expect("parse settings json");
            assert_eq!(parsed, saved);
        });
    }

    #[test]
    fn settings_set_rejects_invalid_values() {
        with_test_env("settings-invalid", |cwd| {
            let error = run_args(&["pal", "settings", "set", "max_fps", "0"], cwd)
                .expect_err("max_fps zero should fail");
            assert!(error.to_string().contains("max_fps must be greater than 0"));

            let error = run_args(&["pal", "settings", "set", "force_tier", "ghost"], cwd)
                .expect_err("invalid force_tier should fail");
            assert!(error.to_string().contains("invalid value `ghost`"));
        });
    }

    #[test]
    fn settings_edit_validates_and_saves_edited_json() {
        with_test_env("settings-edit", |cwd| {
            let root = cwd.parent().expect("project parent");
            let editor_path = root.join("write-settings.sh");
            write_test_editor_script(
                &editor_path,
                "#!/bin/sh\nprintf '%s\n' '{' '  \"max_fps\": 77,' '  \"animation_enabled\": true,' '  \"force_tier\": \"safe\",' '  \"restore_mode\": \"none\",' '  \"probe_cursor_control\": true,' '  \"numeric_fallback_always\": true,' '  \"vs_safeguard\": true,' '  \"debug_overlay\": true' '}' > \"$1\"\n",
            );

            let old_editor = std::env::var_os("EDITOR");
            unsafe {
                std::env::set_var("EDITOR", &editor_path);
            }

            let result = run_args(&["pal", "settings", "edit"], cwd);

            unsafe {
                match old_editor {
                    Some(value) => std::env::set_var("EDITOR", value),
                    None => std::env::remove_var("EDITOR"),
                }
            }

            result.expect("settings edit should succeed");

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let saved = read_settings(&paths.settings_file).expect("read settings");
            assert_eq!(saved.max_fps, 77);
            assert_eq!(saved.force_tier, Some(CapabilityTierName::Safe));
            assert_eq!(saved.restore_mode, RestoreMode::None);
            assert!(saved.vs_safeguard);
            assert!(saved.debug_overlay);
        });
    }

    #[test]
    fn save_list_get_delete_palette() {
        with_test_env("palette-crud", |cwd| {
            let save_output = run_args(
                &[
                    "pal", "palette", "save", "sunset", "--fg", "#112233", "X", "--bg", "1,2,3",
                ],
                cwd,
            )
            .expect("save palette");
            assert_eq!(save_output, vec!["saved palette sunset"]);

            let list_output = run_args(&["pal", "palette", "list"], cwd).expect("list palettes");
            assert_eq!(list_output, vec!["sunset"]);

            let get_output =
                run_args(&["pal", "palette", "get", "sunset"], cwd).expect("get palette");
            let palette: Palette =
                serde_json::from_str(&get_output[0]).expect("parse palette json");
            assert_eq!(palette.name, "sunset");
            assert_eq!(
                palette.fg_sequence,
                Some(vec![
                    ColorOrClear::Rgb(0x11, 0x22, 0x33),
                    ColorOrClear::Clear
                ])
            );
            assert_eq!(palette.bg_sequence, Some(vec![ColorOrClear::Rgb(1, 2, 3)]));

            let delete_output =
                run_args(&["pal", "palette", "delete", "sunset"], cwd).expect("delete palette");
            assert_eq!(delete_output, vec!["deleted palette sunset"]);

            let list_output =
                run_args(&["pal", "palette", "list"], cwd).expect("list palettes after delete");
            assert!(list_output.is_empty());
        });
    }

    #[test]
    fn invalid_color_fails() {
        with_test_env("palette-invalid-color", |cwd| {
            let error = run_args(
                &["pal", "palette", "save", "bad", "--fg", "not-a-color"],
                cwd,
            )
            .expect_err("invalid color should fail");

            assert!(error.to_string().contains("invalid color entry"));
        });
    }

    #[test]
    fn clear_x_entry_is_accepted() {
        with_test_env("palette-clear", |cwd| {
            run_args(&["pal", "palette", "save", "clear", "--fg", "X"], cwd)
                .expect("save clear palette");

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            let palette = object_catalog
                .palettes
                .iter()
                .find(|palette| palette.name == "clear")
                .expect("palette exists");

            assert_eq!(palette.fg_sequence, Some(vec![ColorOrClear::Clear]));
        });
    }

    #[test]
    fn save_list_get_delete_colorpack() {
        with_test_env("colorpack-crud", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
            run_args(&["pal", "palette", "save", "cool", "--bg", "4,5,6"], cwd)
                .expect("save cool palette");

            let save_output = run_args(
                &[
                    "pal",
                    "colorpack",
                    "save",
                    "combo",
                    "--fg-palette",
                    "warm",
                    "--bg-palette",
                    "cool",
                ],
                cwd,
            )
            .expect("save colorpack");
            assert_eq!(save_output, vec!["saved colorpack combo"]);

            let list_output =
                run_args(&["pal", "colorpack", "list"], cwd).expect("list colorpacks");
            assert_eq!(list_output, vec!["combo"]);

            let get_output =
                run_args(&["pal", "colorpack", "get", "combo"], cwd).expect("get colorpack");
            let color_pack: ColorPack =
                serde_json::from_str(&get_output[0]).expect("parse colorpack json");
            assert_eq!(color_pack.name, "combo");
            assert_eq!(color_pack.fg_palette_ref.as_deref(), Some("warm"));
            assert_eq!(color_pack.bg_palette_ref.as_deref(), Some("cool"));

            let delete_output =
                run_args(&["pal", "colorpack", "delete", "combo"], cwd).expect("delete colorpack");
            assert_eq!(delete_output, vec!["deleted colorpack combo"]);

            let list_output =
                run_args(&["pal", "colorpack", "list"], cwd).expect("list colorpacks after delete");
            assert!(list_output.is_empty());
        });
    }

    #[test]
    fn colorpack_missing_both_refs_fails() {
        with_test_env("colorpack-missing-refs", |cwd| {
            let error = run_args(&["pal", "colorpack", "save", "empty"], cwd)
                .expect_err("save should fail");

            assert!(
                error
                    .to_string()
                    .contains("color pack must reference at least one palette source")
            );
        });
    }

    #[test]
    fn colorpack_ref_to_missing_palette_fails() {
        with_test_env("colorpack-missing-palette", |cwd| {
            let error = run_args(
                &[
                    "pal",
                    "colorpack",
                    "save",
                    "broken",
                    "--fg-palette",
                    "ghost",
                ],
                cwd,
            )
            .expect_err("missing palette ref should fail");

            assert!(error.to_string().contains("does not exist"));
        });
    }

    #[test]
    fn play_missing_colorpack_fails() {
        with_test_env("play-missing-colorpack", |cwd| {
            let error = run_args(
                &["pal", "play", "--text", "hello", "--colorpack", "ghost"],
                cwd,
            )
            .expect_err("missing colorpack should fail");

            assert!(error.to_string().contains("not found"));
        });
    }

    #[test]
    fn save_list_get_play_delete_textobject() {
        with_test_env("text-crud", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Full),
                    ..pal_core::Settings::default()
                },
            )
            .expect("write settings");

            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save palette");
            run_args(
                &[
                    "pal",
                    "colorpack",
                    "save",
                    "warmpack",
                    "--fg-palette",
                    "warm",
                ],
                cwd,
            )
            .expect("save colorpack");

            let save_output = run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "hello",
                    "--text",
                    "Hello",
                    "--colorpack",
                    "warmpack",
                ],
                cwd,
            )
            .expect("save text object");
            assert_eq!(save_output, vec!["saved text object hello"]);

            let list_output = run_args(&["pal", "text", "list"], cwd).expect("list text objects");
            assert_eq!(list_output, vec!["hello"]);

            let get_output =
                run_args(&["pal", "text", "get", "hello"], cwd).expect("get text object");
            let text_object: TextObject =
                serde_json::from_str(&get_output[0]).expect("parse textobject json");
            assert_eq!(text_object.name, "hello");
            assert_eq!(text_object.text, "Hello");
            assert_eq!(text_object.color_packs[0].id, "warmpack");

            let play_output = run_args(&["pal", "play", "hello"], cwd).expect("play text object");
            assert_eq!(play_output, vec!["\u{1b}[38;2;17;34;51mHello\u{1b}[0m"]);

            let delete_output =
                run_args(&["pal", "text", "delete", "hello"], cwd).expect("delete text object");
            assert_eq!(delete_output, vec!["deleted text object hello"]);

            let list_output =
                run_args(&["pal", "text", "list"], cwd).expect("list text objects after delete");
            assert!(list_output.is_empty());
        });
    }

    #[test]
    fn text_save_fails_for_missing_colorpack() {
        with_test_env("text-missing-colorpack", |cwd| {
            let error = run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "hello",
                    "--text",
                    "Hello",
                    "--colorpack",
                    "ghost-pack",
                ],
                cwd,
            )
            .expect_err("save text object should fail");

            assert!(
                error
                    .to_string()
                    .contains("colorpack `ghost-pack` not found")
            );
        });
    }

    #[test]
    fn text_delete_missing_is_clear() {
        with_test_env("text-delete-missing", |cwd| {
            let error = run_args(&["pal", "text", "delete", "ghost"], cwd)
                .expect_err("delete missing text object should fail");

            assert!(error.to_string().contains("text object `ghost` not found"));
        });
    }

    #[test]
    fn play_with_existing_colorpack_succeeds() {
        with_test_env("play-existing-colorpack", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Full),
                    ..pal_core::Settings::default()
                },
            )
            .expect("write settings");

            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save palette");
            run_args(
                &[
                    "pal",
                    "colorpack",
                    "save",
                    "warmpack",
                    "--fg-palette",
                    "warm",
                ],
                cwd,
            )
            .expect("save colorpack");

            let output = run_args(
                &["pal", "play", "--text", "hello", "--colorpack", "warmpack"],
                cwd,
            )
            .expect("play succeeds");

            assert_eq!(output, vec!["\u{1b}[38;2;17;34;51mhello\u{1b}[0m"]);
        });
    }

    #[test]
    fn play_saved_textobject_succeeds() {
        with_test_env("play-textobject", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Full),
                    ..pal_core::Settings::default()
                },
            )
            .expect("write settings");

            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save palette");
            run_args(
                &[
                    "pal",
                    "colorpack",
                    "save",
                    "warmpack",
                    "--fg-palette",
                    "warm",
                ],
                cwd,
            )
            .expect("save colorpack");
            persist_text_object(cwd, minimal_text_object("hello-obj", "hello", "warmpack"));

            let output = run_args(&["pal", "play", "hello-obj"], cwd).expect("play textobject");

            assert_eq!(output, vec!["\u{1b}[38;2;17;34;51mhello\u{1b}[0m"]);
        });
    }

    #[test]
    fn play_missing_textobject_fails_clearly() {
        with_test_env("play-missing-textobject", |cwd| {
            let error = run_args(&["pal", "play", "ghost-object"], cwd)
                .expect_err("missing text object should fail");

            assert!(
                error
                    .to_string()
                    .contains("text object `ghost-object` not found")
            );
        });
    }

    #[test]
    fn play_textobject_with_missing_colorpack_fails_clearly() {
        with_test_env("play-textobject-missing-colorpack", |cwd| {
            persist_text_object(
                cwd,
                minimal_text_object("broken-obj", "hello", "ghost-pack"),
            );

            let error = run_args(&["pal", "play", "broken-obj"], cwd)
                .expect_err("missing colorpack should fail");

            assert!(
                error
                    .to_string()
                    .contains("colorpack `ghost-pack` not found")
            );
        });
    }

    #[test]
    fn play_textobject_with_unsupported_fields_does_not_crash() {
        with_test_env("play-textobject-unsupported", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Full),
                    ..pal_core::Settings::default()
                },
            )
            .expect("write settings");

            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save palette");
            run_args(
                &[
                    "pal",
                    "colorpack",
                    "save",
                    "warmpack",
                    "--fg-palette",
                    "warm",
                ],
                cwd,
            )
            .expect("save colorpack");

            let mut text_object = minimal_text_object("advanced-obj", "&name&", "warmpack");
            text_object.refs.push(pal_core::ReferenceBinding {
                key: "name".to_string(),
                value: "alpha".to_string(),
            });
            text_object.scopes.push(ScopeBinding {
                key: "name".to_string(),
                width_override: Some(4),
            });
            text_object.render_policy = RenderPolicy {
                prefer_char_grid: true,
            };
            text_object.run_spec = Some(RunSpec {
                animation_style: Some("pulse".to_string()),
                duration_ms: Some(100),
                duration_mode: pal_core::DurationMode::Fixed,
                interrupt_policy: InterruptPolicy::None,
                render_target: RenderTarget::default(),
                clear_policy: pal_core::ClearPolicy::ClearRect,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
                next: Some("later".to_string()),
                wait_key: Some("enter".to_string()),
                prompt_placement: PromptPlacement::NewLine,
            });
            text_object.spawn_rules.push(SpawnRule {
                target_grid_id: Some("grid-1".to_string()),
            });
            text_object.actions.push(Action {
                id: "fade-1".to_string(),
                kind: ActionKind::Fade,
                start_at_ms: Some(0),
                duration_ms: Some(100),
                easing: Some(Easing::Linear),
                params: std::collections::BTreeMap::new(),
                requires_representation: RepresentationRequirement::CharGrid,
            });
            persist_text_object(cwd, text_object);

            let output = run_args(&["pal", "play", "advanced-obj"], cwd)
                .expect("unsupported fields should not crash play");

            assert_eq!(output, vec!["\u{1b}[38;2;17;34;51malpha \u{1b}[0m"]);
        });
    }

    #[test]
    fn play_pipeline_matches_previous_static_renderer_for_basic_text() {
        let style = test_style(Some(vec![ColorOrClear::Rgb(17, 34, 51)]));
        let scene = build_play_scene("hello", &style, CapabilityTierName::Full, true);

        assert_eq!(
            serialize_scene_once(&scene),
            render_static_text(&StaticRenderSpec {
                text: "hello".to_string(),
                fg_sequence: style.fg_sequence.clone(),
                bg_sequence: style.bg_sequence.clone(),
                tier: CapabilityTierName::Full,
                cycle_sequences: true,
            })
        );
    }

    #[test]
    fn play_pipeline_plain_tier_emits_plain_text() {
        let style = test_style(Some(vec![ColorOrClear::Rgb(17, 34, 51)]));
        let scene = build_play_scene("hello", &style, CapabilityTierName::Plain, true);

        assert_eq!(serialize_scene_once(&scene), "hello");
    }

    #[test]
    fn play_pipeline_simple_text_uses_clip_preview_without_overflow() {
        let style = test_style(Some(vec![ColorOrClear::Rgb(17, 34, 51)]));
        let scene = build_play_scene("simple", &style, CapabilityTierName::Full, true);

        assert_eq!(scene.frames.len(), 1);
        assert_eq!(scene.frames[0].plain_text(), "simple");
        assert_eq!(
            scene.frames[0].overflow_mode,
            Some(pal_core::OverflowMode::Clip)
        );
        assert!(scene.frames[0].overflow_applications.is_empty());
    }

    #[test]
    fn play_pipeline_falls_back_when_parser_would_change_visible_text() {
        let style = test_style(Some(vec![ColorOrClear::Rgb(17, 34, 51)]));
        let scene = build_play_scene("+%3+", &style, CapabilityTierName::Full, true);

        assert_eq!(scene.frames[0].plain_text(), "+%3+");
        assert_eq!(scene.frames[0].overflow_mode, None);
        assert!(scene.frames[0].overflow_applications.is_empty());
        assert_eq!(
            serialize_scene_once(&scene),
            "\u{1b}[38;2;17;34;51m+%3+\u{1b}[0m"
        );
    }

    #[test]
    fn play_no_cycle_keeps_last_style_when_sequence_is_shorter() {
        with_test_env("play-no-cycle", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Full),
                    ..pal_core::Settings::default()
                },
            )
            .expect("write settings");

            run_args(
                &[
                    "pal", "palette", "save", "warm", "--fg", "#112233", "#445566",
                ],
                cwd,
            )
            .expect("save palette");
            run_args(
                &[
                    "pal",
                    "colorpack",
                    "save",
                    "warmpack",
                    "--fg-palette",
                    "warm",
                ],
                cwd,
            )
            .expect("save colorpack");

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "--text",
                    "abcd",
                    "--colorpack",
                    "warmpack",
                    "--no-cycle",
                ],
                cwd,
            )
            .expect("play succeeds");

            assert_eq!(
                output,
                vec!["\u{1b}[38;2;17;34;51ma\u{1b}[38;2;68;85;102mbcd\u{1b}[0m"]
            );
        });
    }
}
