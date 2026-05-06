use anyhow::{Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use pal_core::{
    Action, ActionKind, Anchor, CapabilityTierName, ClearPolicy, ClipPolicy, ColorOrClear,
    HeightMode, MacroTable, MaterializationOptions, MaterializedDocument, PlaceholderValue,
    PlaceholderValueTable, RandomizerActionKind, RandomizerProfile, RenderTarget,
    RepresentationRequirement, ResolvedColorPackStyle, RestoreMode, Settings, TextObject, U16Range,
    UniformGridTarget, ValidationError, WidthMode, delete_color_pack, delete_palette,
    delete_randomizer_profile, delete_text_object, get_color_pack, get_palette,
    get_randomizer_profile, get_text_object, list_color_pack_names, list_palette_names,
    list_randomizer_profile_names, list_text_object_names, materialize_replacements,
    parse_color_sequence, parse_v0, read_settings, resolve_color_pack_style, save_color_pack,
    save_palette, save_randomizer_profile, save_text_object, write_settings,
};
use pal_render::{
    ActionMotionSpec, MotionActionKind, MotionDirection, RenderLine, RenderPlacement, RenderScene,
    RenderSegment, RenderStyle, TextFrameSpec, compose_materialized_scene_with_phase,
    compose_materialized_scene_with_phase_and_actions, compose_text_scene_with_phase,
    compose_text_scene_with_phase_and_actions, extract_motion_actions,
};
use pal_runtime::{
    ProjectPaths, RuntimeAnimationConfig, RuntimeClearAction, RuntimeCursorAction,
    RuntimeRestoreAction, detect_current_capability_tier, execute_scene_frames, execute_scene_once,
    initialize_workspace, load_global_object_catalog, load_global_settings, plan_animation_config,
    plan_scene_for_target_execution, save_global_object_catalog, save_global_settings,
    serialize_scene_once, write_scene_frames, write_scene_frames_preview,
};
use pal_wizard::{direct_jump_tags, palette_wizard_choices, root_entries};
use serde_json::json;
use std::collections::BTreeMap;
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
    Randomizer {
        #[command(subcommand)]
        command: RandomizerCommand,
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
        #[arg(long = "debug-plan", default_value_t = false)]
        debug_plan: bool,
        #[arg(long = "execute-target", default_value_t = false)]
        execute_target: bool,
        #[arg(long = "animate", default_value_t = false)]
        animate: bool,
        #[arg(long = "preview", requires = "animate", default_value_t = false)]
        preview: bool,
        #[arg(
            long = "preview-controls",
            requires = "preview",
            default_value_t = false
        )]
        preview_controls: bool,
        #[arg(long = "loop", requires = "preview", default_value_t = false)]
        loop_playback: bool,
        #[arg(long = "frames")]
        frames: Option<u16>,
        #[arg(long = "fps")]
        fps: Option<u16>,
        #[arg(long = "frame-separator")]
        frame_separator: Option<String>,
        #[arg(long = "clear-each-frame", default_value_t = false)]
        clear_each_frame: bool,
        #[arg(long = "hide-cursor", requires = "animate", default_value_t = false)]
        hide_cursor: bool,
        #[arg(
            long = "randomize-on-start",
            requires = "preview_controls",
            default_value_t = false
        )]
        randomize_on_start: bool,
        #[arg(long = "randomizer", requires = "preview_controls")]
        randomizer: Option<String>,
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
pub enum RandomizerCommand {
    List,
    Get {
        name: String,
    },
    Save {
        name: String,
        #[arg(long = "action", num_args = 1..)]
        action: Vec<String>,
        #[arg(long = "interval-range", default_value = "1..4")]
        interval_range: String,
        #[arg(long = "start-range", default_value = "0..8")]
        start_range: String,
        #[arg(long = "duration-range", default_value = "1..12")]
        duration_range: String,
        #[arg(long = "duration-optional", default_value_t = true, num_args = 1)]
        duration_optional: bool,
        #[arg(long = "action-count-range", default_value = "1..4")]
        action_count_range: String,
        #[arg(long = "phase-offset-range", default_value = "1..120")]
        phase_offset_range: String,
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
        #[arg(long = "action")]
        action: Vec<String>,
        #[arg(long = "grid", requires = "cell")]
        grid: Option<String>,
        #[arg(long = "cell", requires = "grid")]
        cell: Option<String>,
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
    Colorpack,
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

#[derive(Debug, Clone)]
enum PlaySceneSource {
    DirectText(String),
    Materialized(MaterializedDocument),
}

#[derive(Debug, Clone)]
struct PlaySceneTemplate {
    source: PlaySceneSource,
    placement: RenderPlacement,
    tier: CapabilityTierName,
    fg_sequence: Option<Vec<ColorOrClear>>,
    bg_sequence: Option<Vec<ColorOrClear>>,
    cycle_sequences: bool,
    motion_actions: Vec<ActionMotionSpec>,
    uniform_grid_target: Option<UniformGridTarget>,
}

impl PlaySceneTemplate {
    fn scene_for_phase(&self, phase: usize) -> RenderScene {
        self.scene_for_phase_with_overrides(phase, None)
    }

    fn scene_for_phase_with_overrides(
        &self,
        phase: usize,
        motion_actions_override: Option<&[ActionMotionSpec]>,
    ) -> RenderScene {
        let motion_actions = motion_actions_override.unwrap_or(&self.motion_actions);
        let mut scene = match &self.source {
            PlaySceneSource::DirectText(text) => {
                let spec = TextFrameSpec {
                    text: text.clone(),
                    fg_sequence: self.fg_sequence.clone(),
                    bg_sequence: self.bg_sequence.clone(),
                    tier: self.tier,
                    cycle_sequences: self.cycle_sequences,
                    placement: self.placement.clone(),
                    overflow_applications: Vec::new(),
                };
                if motion_actions.is_empty() {
                    compose_text_scene_with_phase(&spec, phase)
                } else {
                    compose_text_scene_with_phase_and_actions(&spec, motion_actions, phase)
                }
            }
            PlaySceneSource::Materialized(document) => {
                if motion_actions.is_empty() {
                    compose_materialized_scene_with_phase(
                        document,
                        self.placement.clone(),
                        self.tier,
                        self.fg_sequence.clone(),
                        self.bg_sequence.clone(),
                        self.cycle_sequences,
                        phase,
                    )
                } else {
                    compose_materialized_scene_with_phase_and_actions(
                        document,
                        self.placement.clone(),
                        self.tier,
                        self.fg_sequence.clone(),
                        self.bg_sequence.clone(),
                        self.cycle_sequences,
                        motion_actions,
                        phase,
                    )
                }
            }
        };
        if let Some(target) = &self.uniform_grid_target {
            apply_uniform_grid_target_to_scene(&mut scene, target);
        }
        scene
    }

    fn scene(&self) -> RenderScene {
        self.scene_for_phase(0)
    }

    fn seed_material(&self) -> String {
        let source_text = match &self.source {
            PlaySceneSource::DirectText(text) => text.clone(),
            PlaySceneSource::Materialized(document) => document.output_lines.join("\n"),
        };
        format!(
            "{}|{}|{}|{}|{}",
            source_text,
            self.fg_sequence
                .as_ref()
                .map(|seq| seq.len().to_string())
                .unwrap_or_else(|| "0".to_string()),
            self.bg_sequence
                .as_ref()
                .map(|seq| seq.len().to_string())
                .unwrap_or_else(|| "0".to_string()),
            self.motion_actions.len(),
            self.uniform_grid_target.is_some()
        )
    }
}

fn apply_uniform_grid_target_to_scene(scene: &mut RenderScene, target: &UniformGridTarget) {
    for frame in &mut scene.frames {
        let cell_height = frame.lines.len().max(1);
        let cell_width = frame
            .lines
            .iter()
            .map(RenderLine::plain_text)
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(1)
            .max(1);

        let prefix_rows = usize::from(target.cell_row) * cell_height;
        let prefix_cols = usize::from(target.cell_col) * cell_width;
        let prefix_spaces = " ".repeat(prefix_cols);

        let mut shifted = Vec::with_capacity(prefix_rows + frame.lines.len());
        shifted.extend((0..prefix_rows).map(|_| RenderLine::default()));
        shifted.extend(frame.lines.iter().cloned().map(|mut line| {
            if !prefix_spaces.is_empty() {
                line.segments.insert(
                    0,
                    RenderSegment {
                        text: prefix_spaces.clone(),
                        style: RenderStyle::default(),
                    },
                );
            }
            line
        }));
        frame.lines = shifted;
    }
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    let cwd = std::env::current_dir()?;
    let stdin = io::stdin();
    let stdout = io::stdout();
    run_cli_with_io(cli, &cwd, stdin.lock(), stdout.lock())
}

pub fn run_with(cli: Cli) -> Result<Vec<String>> {
    let cwd = std::env::current_dir()?;
    run_with_in(cli, &cwd)
}

fn run_cli_with_io<R: BufRead, W: Write>(
    cli: Cli,
    cwd: &std::path::Path,
    input: R,
    mut output: W,
) -> Result<()> {
    if !cli.list_tags && cli.command.is_none() {
        return run_root_wizard_session(input, output);
    }

    if matches!(
        cli.command,
        Some(Command::Wizard {
            mode: WizardMode::Colors,
        })
    ) {
        return run_palette_wizard_session(cwd, input, output);
    }

    if matches!(
        cli.command,
        Some(Command::Wizard {
            mode: WizardMode::Colorpack,
        })
    ) {
        return run_color_pack_wizard_session(cwd, input, output);
    }

    if matches!(
        cli.command,
        Some(Command::Wizard {
            mode: WizardMode::Text,
        })
    ) {
        return run_text_wizard_session(cwd, input, output);
    }

    if let Some(Command::Play {
        name,
        text,
        colorpack,
        no_cycle,
        debug_plan,
        execute_target,
        animate,
        preview,
        preview_controls,
        loop_playback,
        frames,
        fps,
        frame_separator,
        clear_each_frame,
        hide_cursor,
        randomize_on_start,
        randomizer,
    }) = &cli.command
        && *animate
        && !*debug_plan
    {
        return run_play_animation_session(
            name.as_deref(),
            text.as_deref(),
            colorpack.as_deref(),
            *no_cycle,
            *execute_target,
            *frames,
            *fps,
            *preview,
            *preview_controls,
            *loop_playback,
            frame_separator.as_deref(),
            *clear_each_frame,
            *hide_cursor,
            *randomize_on_start,
            randomizer.as_deref(),
            cwd,
            output,
        );
    }

    let lines = run_with_in(cli, cwd)?;
    for line in lines {
        writeln!(output, "{line}")?;
    }
    Ok(())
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
        Some(Command::Randomizer { command }) => run_randomizer_command(command, cwd),
        Some(Command::Play {
            name,
            text,
            colorpack,
            no_cycle,
            debug_plan,
            execute_target,
            animate,
            preview,
            preview_controls,
            loop_playback,
            frames,
            fps,
            frame_separator,
            clear_each_frame,
            hide_cursor,
            randomize_on_start,
            randomizer,
        }) => run_play_command(
            name.as_deref(),
            text.as_deref(),
            colorpack.as_deref(),
            no_cycle,
            debug_plan,
            execute_target,
            animate,
            preview,
            preview_controls,
            loop_playback,
            frames,
            fps,
            frame_separator.as_deref(),
            clear_each_frame,
            hide_cursor,
            randomize_on_start,
            randomizer.as_deref(),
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
        "2" => RootWizardAction::Hint("Use: pal wizard colorpack"),
        "3" => RootWizardAction::Hint("Use: pal wizard text"),
        "4" => RootWizardAction::Hint("GridObject wizard not implemented yet"),
        "5" => RootWizardAction::Hint("Use: pal play --text ... --colorpack ..."),
        "6" => RootWizardAction::Hint("Use: pal settings get|set|edit"),
        "q" | "\u{1b}" => RootWizardAction::Exit,
        _ => RootWizardAction::Invalid,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaletteWizardAction {
    AddPreset(&'static str),
    AddRgb,
    Save,
    Cancel,
    Invalid,
}

fn run_palette_wizard_session<R: BufRead, W: Write>(
    cwd: &Path,
    mut input: R,
    mut output: W,
) -> Result<()> {
    let (paths, mut object_catalog) = load_global_object_catalog(cwd)?;
    let mut sequence_entries = Vec::new();
    let mut line = String::new();

    write_palette_wizard_menu(&mut output, &sequence_entries)?;

    loop {
        line.clear();
        let bytes_read = input.read_line(&mut line)?;
        if bytes_read == 0 {
            return Ok(());
        }

        match interpret_palette_wizard_input(&line) {
            PaletteWizardAction::AddPreset(value) => {
                sequence_entries.push(value.to_string());
                writeln!(output, "Added {value}")?;
                write_palette_wizard_menu(&mut output, &sequence_entries)?;
            }
            PaletteWizardAction::AddRgb => {
                writeln!(output, "Enter RGB value (#RRGGBB or r,g,b):")?;
                output.flush()?;

                line.clear();
                let bytes_read = input.read_line(&mut line)?;
                if bytes_read == 0 {
                    return Ok(());
                }

                let value = line.trim();
                if is_cancel_input(value) {
                    writeln!(output, "Palette wizard cancelled")?;
                    return Ok(());
                }
                if value.is_empty() {
                    writeln!(output, "RGB entry cancelled")?;
                    write_palette_wizard_menu(&mut output, &sequence_entries)?;
                    continue;
                }

                let rgb_entry = vec![value.to_string()];
                match parse_color_sequence(&rgb_entry) {
                    Ok(_) => {
                        sequence_entries.push(value.to_string());
                        writeln!(output, "Added {value}")?;
                    }
                    Err(error) => {
                        writeln!(output, "Invalid RGB entry: {error}")?;
                    }
                }

                write_palette_wizard_menu(&mut output, &sequence_entries)?;
            }
            PaletteWizardAction::Save => {
                if sequence_entries.is_empty() {
                    writeln!(output, "Sequence is empty")?;
                    write_palette_wizard_menu(&mut output, &sequence_entries)?;
                    continue;
                }

                writeln!(output, "Enter palette name:")?;
                output.flush()?;

                line.clear();
                let bytes_read = input.read_line(&mut line)?;
                if bytes_read == 0 {
                    return Ok(());
                }

                let name = line.trim();
                if is_cancel_input(name) {
                    writeln!(output, "Palette wizard cancelled")?;
                    return Ok(());
                }
                if name.is_empty() {
                    writeln!(output, "Save cancelled")?;
                    write_palette_wizard_menu(&mut output, &sequence_entries)?;
                    continue;
                }

                let fg_sequence = parse_color_sequence(&sequence_entries)?;
                match save_palette(&mut object_catalog, name, Some(fg_sequence), None) {
                    Ok(()) => {
                        save_global_object_catalog(&paths, &object_catalog)?;
                        writeln!(output, "saved palette {name}")?;
                        return Ok(());
                    }
                    Err(error) => {
                        writeln!(output, "Save failed: {error}")?;
                        write_palette_wizard_menu(&mut output, &sequence_entries)?;
                    }
                }
            }
            PaletteWizardAction::Cancel => {
                writeln!(output, "Palette wizard cancelled")?;
                return Ok(());
            }
            PaletteWizardAction::Invalid => {
                writeln!(output, "Invalid input")?;
                write_palette_wizard_menu(&mut output, &sequence_entries)?;
            }
        }
    }
}

fn write_palette_wizard_menu<W: Write>(
    output: &mut W,
    sequence_entries: &[String],
) -> io::Result<()> {
    writeln!(output, "Palette Wizard")?;
    for choice in palette_wizard_choices() {
        writeln!(
            output,
            "{}. {} ({})",
            choice.key, choice.label, choice.parser_value
        )?;
    }
    writeln!(output, "r. RGB entry")?;
    writeln!(output, "x. Clear (X)")?;
    writeln!(output, "s. Save palette")?;
    writeln!(output, "q. Cancel")?;
    writeln!(
        output,
        "Current sequence: {}",
        render_palette_sequence(sequence_entries)
    )?;
    output.flush()
}

fn render_palette_sequence(sequence_entries: &[String]) -> String {
    if sequence_entries.is_empty() {
        "(empty)".to_string()
    } else {
        format!("[{}]", sequence_entries.join(", "))
    }
}

fn interpret_palette_wizard_input(input: &str) -> PaletteWizardAction {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return PaletteWizardAction::Cancel;
    }
    if is_cancel_input(trimmed) {
        return PaletteWizardAction::Cancel;
    }

    let mut chars = trimmed.chars();
    let Some(key) = chars.next().map(|ch| ch.to_ascii_lowercase()) else {
        return PaletteWizardAction::Invalid;
    };
    if chars.next().is_some() {
        return PaletteWizardAction::Invalid;
    }

    for choice in palette_wizard_choices() {
        if choice.key == key {
            return PaletteWizardAction::AddPreset(choice.parser_value);
        }
    }

    match key {
        'r' => PaletteWizardAction::AddRgb,
        'x' => PaletteWizardAction::AddPreset("X"),
        's' => PaletteWizardAction::Save,
        _ => PaletteWizardAction::Invalid,
    }
}

fn is_cancel_input(input: &str) -> bool {
    matches!(input, "q" | "Q" | "\u{1b}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct KeyedPaletteChoice {
    key: char,
    name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaletteSelectionAction {
    Select(char),
    Skip,
    Cancel,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PaletteSelectionOutcome {
    Chosen(Option<String>),
    Cancelled,
    EndOfInput,
}

fn run_color_pack_wizard_session<R: BufRead, W: Write>(
    cwd: &Path,
    mut input: R,
    mut output: W,
) -> Result<()> {
    let (paths, mut object_catalog) = load_global_object_catalog(cwd)?;
    let palette_choices = keyed_palette_choices(&list_palette_names(&object_catalog));
    if palette_choices.is_empty() {
        writeln!(
            output,
            "No palettes available. Create one with `pal wizard colors` or `pal palette save`."
        )?;
        return Ok(());
    }

    let mut line = String::new();
    let mut fg_palette: Option<String> = None;
    let mut bg_palette: Option<String> = None;

    loop {
        write_color_pack_wizard_menu(&mut output, &palette_choices, &fg_palette, &bg_palette)?;

        fg_palette = match prompt_optional_palette_choice(
            "Choose FG palette (0 to skip):",
            &palette_choices,
            &mut input,
            &mut output,
        )? {
            PaletteSelectionOutcome::Chosen(selection) => selection,
            PaletteSelectionOutcome::Cancelled => {
                writeln!(output, "ColorPack wizard cancelled")?;
                return Ok(());
            }
            PaletteSelectionOutcome::EndOfInput => return Ok(()),
        };
        bg_palette = match prompt_optional_palette_choice(
            "Choose BG palette (0 to skip):",
            &palette_choices,
            &mut input,
            &mut output,
        )? {
            PaletteSelectionOutcome::Chosen(selection) => selection,
            PaletteSelectionOutcome::Cancelled => {
                writeln!(output, "ColorPack wizard cancelled")?;
                return Ok(());
            }
            PaletteSelectionOutcome::EndOfInput => return Ok(()),
        };

        if fg_palette.is_none() && bg_palette.is_none() {
            writeln!(output, "Select at least one palette source")?;
            continue;
        }

        writeln!(output, "Enter colorpack name:")?;
        output.flush()?;

        line.clear();
        let bytes_read = input.read_line(&mut line)?;
        if bytes_read == 0 {
            return Ok(());
        }

        let name = line.trim();
        if is_cancel_input(name) {
            writeln!(output, "ColorPack wizard cancelled")?;
            return Ok(());
        }
        if name.is_empty() {
            writeln!(output, "Save cancelled")?;
            continue;
        }

        match save_color_pack(
            &mut object_catalog,
            name,
            fg_palette.as_deref(),
            bg_palette.as_deref(),
        ) {
            Ok(()) => {
                save_global_object_catalog(&paths, &object_catalog)?;
                writeln!(output, "saved colorpack {name}")?;
                return Ok(());
            }
            Err(error) => {
                writeln!(output, "Save failed: {error}")?;
            }
        }
    }
}

fn run_text_wizard_session<R: BufRead, W: Write>(
    cwd: &Path,
    mut input: R,
    mut output: W,
) -> Result<()> {
    let (paths, mut object_catalog) = load_global_object_catalog(cwd)?;
    let color_pack_choices = keyed_palette_choices(&list_color_pack_names(&object_catalog));
    if color_pack_choices.is_empty() {
        writeln!(
            output,
            "No colorpacks available. Create one with `pal wizard colorpack` or `pal colorpack save`."
        )?;
        return Ok(());
    }

    let name = match prompt_non_empty_line(
        "Enter text object name:",
        "TextObject wizard cancelled",
        &mut input,
        &mut output,
    )? {
        Some(name) => name,
        None => return Ok(()),
    };
    let text = match prompt_raw_text_line(
        "Enter raw text body:",
        "TextObject wizard cancelled",
        &mut input,
        &mut output,
    )? {
        Some(text) => text,
        None => return Ok(()),
    };

    write_text_wizard_menu(&mut output, &color_pack_choices, &name, &text)?;
    let colorpack = match prompt_required_named_choice(
        "Choose ColorPack:",
        &color_pack_choices,
        &mut input,
        &mut output,
    )? {
        PaletteSelectionOutcome::Chosen(Some(selection)) => selection,
        PaletteSelectionOutcome::Chosen(None) => unreachable!("required selection cannot skip"),
        PaletteSelectionOutcome::Cancelled => {
            writeln!(output, "TextObject wizard cancelled")?;
            return Ok(());
        }
        PaletteSelectionOutcome::EndOfInput => return Ok(()),
    };

    save_text_object(
        &mut object_catalog,
        minimal_text_object(&name, &text, &colorpack, &[], None)?,
    )?;
    save_global_object_catalog(&paths, &object_catalog)?;
    writeln!(output, "saved text object {name}")?;
    Ok(())
}

fn write_color_pack_wizard_menu<W: Write>(
    output: &mut W,
    palette_choices: &[KeyedPaletteChoice],
    fg_palette: &Option<String>,
    bg_palette: &Option<String>,
) -> io::Result<()> {
    writeln!(output, "ColorPack Wizard")?;
    for choice in palette_choices {
        writeln!(output, "{}. {}", choice.key, choice.name)?;
    }
    writeln!(output, "0. Skip")?;
    writeln!(output, "q. Cancel")?;
    writeln!(
        output,
        "Current selection: FG={}, BG={}",
        fg_palette.as_deref().unwrap_or("(skip)"),
        bg_palette.as_deref().unwrap_or("(skip)")
    )?;
    output.flush()
}

fn prompt_optional_palette_choice<R: BufRead, W: Write>(
    prompt: &str,
    palette_choices: &[KeyedPaletteChoice],
    input: &mut R,
    output: &mut W,
) -> Result<PaletteSelectionOutcome> {
    let mut line = String::new();

    loop {
        writeln!(output, "{prompt}")?;
        output.flush()?;

        line.clear();
        let bytes_read = input.read_line(&mut line)?;
        if bytes_read == 0 {
            return Ok(PaletteSelectionOutcome::EndOfInput);
        }

        match interpret_palette_selection_input(&line) {
            PaletteSelectionAction::Select(key) => {
                if let Some(choice) = palette_choices.iter().find(|choice| choice.key == key) {
                    writeln!(output, "Selected {}", choice.name)?;
                    return Ok(PaletteSelectionOutcome::Chosen(Some(choice.name.clone())));
                }

                writeln!(output, "Invalid input")?;
            }
            PaletteSelectionAction::Skip => {
                writeln!(output, "Skipped")?;
                return Ok(PaletteSelectionOutcome::Chosen(None));
            }
            PaletteSelectionAction::Cancel => {
                return Ok(PaletteSelectionOutcome::Cancelled);
            }
            PaletteSelectionAction::Invalid => {
                writeln!(output, "Invalid input")?;
            }
        }
    }
}

fn prompt_required_named_choice<R: BufRead, W: Write>(
    prompt: &str,
    choices: &[KeyedPaletteChoice],
    input: &mut R,
    output: &mut W,
) -> Result<PaletteSelectionOutcome> {
    loop {
        match prompt_optional_palette_choice(prompt, choices, input, output)? {
            PaletteSelectionOutcome::Chosen(None) => {
                writeln!(output, "Invalid input")?;
            }
            outcome => return Ok(outcome),
        }
    }
}

fn prompt_non_empty_line<R: BufRead, W: Write>(
    prompt: &str,
    cancel_message: &str,
    input: &mut R,
    output: &mut W,
) -> Result<Option<String>> {
    let mut line = String::new();

    loop {
        writeln!(output, "{prompt}")?;
        output.flush()?;

        line.clear();
        let bytes_read = input.read_line(&mut line)?;
        if bytes_read == 0 {
            return Ok(None);
        }

        let value = line.trim();
        if is_cancel_input(value) {
            writeln!(output, "{cancel_message}")?;
            return Ok(None);
        }
        if value.is_empty() {
            writeln!(output, "Name cannot be empty")?;
            continue;
        }

        return Ok(Some(value.to_string()));
    }
}

fn prompt_raw_text_line<R: BufRead, W: Write>(
    prompt: &str,
    cancel_message: &str,
    input: &mut R,
    output: &mut W,
) -> Result<Option<String>> {
    let mut line = String::new();

    writeln!(output, "{prompt}")?;
    output.flush()?;

    let bytes_read = input.read_line(&mut line)?;
    if bytes_read == 0 {
        return Ok(None);
    }

    let value = line.trim_end_matches(&['\r', '\n'][..]);
    if is_cancel_input(value) {
        writeln!(output, "{cancel_message}")?;
        return Ok(None);
    }

    Ok(Some(value.to_string()))
}

fn keyed_palette_choices(palette_names: &[String]) -> Vec<KeyedPaletteChoice> {
    palette_names
        .iter()
        .zip(selection_keys())
        .map(|(name, key)| KeyedPaletteChoice {
            key,
            name: name.clone(),
        })
        .collect()
}

fn selection_keys() -> impl Iterator<Item = char> {
    "123456789abcdefghijklmnoprstuvwxyz".chars()
}

fn interpret_palette_selection_input(input: &str) -> PaletteSelectionAction {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return PaletteSelectionAction::Invalid;
    }
    if is_cancel_input(trimmed) {
        return PaletteSelectionAction::Cancel;
    }

    let mut chars = trimmed.chars();
    let Some(key) = chars.next().map(|ch| ch.to_ascii_lowercase()) else {
        return PaletteSelectionAction::Invalid;
    };
    if chars.next().is_some() {
        return PaletteSelectionAction::Invalid;
    }

    match key {
        '0' => PaletteSelectionAction::Skip,
        '1'..='9' | 'a'..='z' => PaletteSelectionAction::Select(key),
        _ => PaletteSelectionAction::Invalid,
    }
}

fn write_text_wizard_menu<W: Write>(
    output: &mut W,
    color_pack_choices: &[KeyedPaletteChoice],
    name: &str,
    text: &str,
) -> io::Result<()> {
    writeln!(output, "TextObject Wizard")?;
    writeln!(output, "Name: {name}")?;
    writeln!(output, "Text: {text}")?;
    for choice in color_pack_choices {
        writeln!(output, "{}. {}", choice.key, choice.name)?;
    }
    writeln!(output, "q. Cancel")?;
    output.flush()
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
            action,
            grid,
            cell,
        } => {
            let uniform_grid_target = parse_uniform_grid_target(grid.as_deref(), cell.as_deref())?;
            save_text_object(
                &mut object_catalog,
                minimal_text_object(&name, &text, &colorpack, &action, uniform_grid_target)?,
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

fn run_randomizer_command(command: RandomizerCommand, cwd: &Path) -> Result<Vec<String>> {
    let (paths, mut object_catalog) = load_global_object_catalog(cwd)?;

    match command {
        RandomizerCommand::List => Ok(list_randomizer_profile_names(&object_catalog)),
        RandomizerCommand::Get { name } => Ok(vec![serde_json::to_string_pretty(
            get_randomizer_profile(&object_catalog, &name)?,
        )?]),
        RandomizerCommand::Save {
            name,
            action,
            interval_range,
            start_range,
            duration_range,
            duration_optional,
            action_count_range,
            phase_offset_range,
        } => {
            let action_pool = action
                .iter()
                .map(|raw| parse_randomizer_action_kind(raw))
                .collect::<Result<Vec<_>>>()?;
            let profile = RandomizerProfile {
                name: name.clone(),
                action_pool,
                interval_range: parse_u16_range(&interval_range)?,
                start_range: parse_u16_range(&start_range)?,
                duration_range: parse_u16_range(&duration_range)?,
                duration_optional,
                action_count_range: parse_u16_range(&action_count_range)?,
                phase_offset_range: parse_u16_range(&phase_offset_range)?,
            };
            save_randomizer_profile(&mut object_catalog, profile)?;
            save_global_object_catalog(&paths, &object_catalog)?;
            Ok(vec![format!("saved randomizer {name}")])
        }
        RandomizerCommand::Delete { name } => {
            delete_randomizer_profile(&mut object_catalog, &name)?;
            save_global_object_catalog(&paths, &object_catalog)?;
            Ok(vec![format!("deleted randomizer {name}")])
        }
    }
}

fn run_play_command(
    name: Option<&str>,
    text: Option<&str>,
    colorpack: Option<&str>,
    no_cycle: bool,
    debug_plan: bool,
    execute_target: bool,
    animate: bool,
    preview: bool,
    preview_controls: bool,
    loop_playback: bool,
    frames: Option<u16>,
    fps: Option<u16>,
    frame_separator: Option<&str>,
    clear_each_frame: bool,
    hide_cursor: bool,
    randomize_on_start: bool,
    randomizer: Option<&str>,
    cwd: &Path,
) -> Result<Vec<String>> {
    if preview && !animate {
        bail!("`--preview` can only be used with `--animate`");
    }
    if preview_controls && !preview {
        bail!("`--preview-controls` can only be used with `--preview`");
    }
    if loop_playback && (!animate || !preview) {
        bail!("`--loop` can only be used with `--animate --preview`");
    }

    let playback = prepare_playback_request(name, text, colorpack, no_cycle, execute_target, cwd)?;

    if animate {
        let animation_config = resolve_animation_config_from_inputs(
            &playback.settings,
            frames,
            fps,
            execute_target,
            preview,
            preview_controls,
            loop_playback,
            frame_separator,
            clear_each_frame,
            hide_cursor,
            randomize_on_start,
        )?;
        let profile = resolve_randomizer_profile_for_play(randomizer, &playback.object_catalog)?;
        let state = if animation_config.randomize_on_start {
            PreviewRandomizer::new(randomizer_seed_from_playback(&playback.template))
                .next_state(&animation_config, profile.as_ref())
        } else {
            PreviewRandomizedState::default()
        };
        let scenes = playback_scenes_for_animation(&playback.template, &animation_config, &state);
        if debug_plan {
            return Ok(vec![render_animation_debug_plan(
                &scenes,
                &animation_config,
                profile.as_ref(),
            )?]);
        }

        let output = execute_scene_frames(&scenes, &animation_config);
        return Ok(vec![output.output]);
    }

    let scene = playback.template.scene();

    if debug_plan {
        return Ok(vec![render_scene_debug_plan(
            &scene,
            playback.execute_target,
        )?]);
    }

    if playback.execute_target {
        return Ok(vec![execute_scene_once(&scene)]);
    }

    Ok(vec![serialize_scene_once(&scene)])
}

fn run_play_animation_session<W: Write>(
    name: Option<&str>,
    text: Option<&str>,
    colorpack: Option<&str>,
    no_cycle: bool,
    execute_target: bool,
    frames: Option<u16>,
    fps: Option<u16>,
    preview: bool,
    preview_controls: bool,
    loop_playback: bool,
    frame_separator: Option<&str>,
    clear_each_frame: bool,
    hide_cursor: bool,
    randomize_on_start: bool,
    randomizer: Option<&str>,
    cwd: &Path,
    output: W,
) -> Result<()> {
    let playback = prepare_playback_request(name, text, colorpack, no_cycle, execute_target, cwd)?;
    let animation_config = resolve_animation_config_from_inputs(
        &playback.settings,
        frames,
        fps,
        execute_target,
        preview,
        preview_controls,
        loop_playback,
        frame_separator,
        clear_each_frame,
        hide_cursor,
        randomize_on_start,
    )?;
    let randomizer_seed = randomizer_seed_from_playback(&playback.template);
    let mut preview_randomizer = PreviewRandomizer::new(randomizer_seed);
    let profile = resolve_randomizer_profile_for_play(randomizer, &playback.object_catalog)?;
    let mut state = if animation_config.randomize_on_start {
        preview_randomizer.next_state(&animation_config, profile.as_ref())
    } else {
        PreviewRandomizedState::default()
    };

    if preview {
        let mut writer = output;
        loop {
            let scenes =
                playback_scenes_for_animation(&playback.template, &animation_config, &state);
            let randomize_requested =
                write_scene_frames_preview(&scenes, &animation_config, &mut writer)?;
            if !(animation_config.randomizer_enabled && randomize_requested) {
                break;
            }
            state = preview_randomizer.next_state(&animation_config, profile.as_ref());
        }
    } else {
        let scenes = playback_scenes_for_animation(&playback.template, &animation_config, &state);
        write_scene_frames(&scenes, &animation_config, output)?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct PreparedPlayback {
    settings: Settings,
    execute_target: bool,
    template: PlaySceneTemplate,
    object_catalog: pal_core::ObjectCatalog,
}

fn prepare_playback_request(
    name: Option<&str>,
    text: Option<&str>,
    colorpack: Option<&str>,
    no_cycle: bool,
    execute_target: bool,
    cwd: &Path,
) -> Result<PreparedPlayback> {
    let (_, settings) = load_global_settings(cwd)?;
    let tier = detect_current_capability_tier(&settings);
    let cycle_sequences = !no_cycle;
    let (_, object_catalog) = load_global_object_catalog(cwd)?;

    let template = match (name, text, colorpack) {
        (Some(name), None, None) => {
            build_text_object_scene_template(name, &object_catalog, tier, cycle_sequences)?
        }
        (None, Some(text), Some(colorpack)) => {
            let style = resolve_color_pack_style(&object_catalog, colorpack)?;
            build_play_scene_template(text, &style, tier, cycle_sequences)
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

    Ok(PreparedPlayback {
        settings,
        execute_target,
        template,
        object_catalog,
    })
}

fn resolve_animation_config_from_inputs(
    settings: &Settings,
    frames: Option<u16>,
    fps: Option<u16>,
    execute_target: bool,
    preview: bool,
    preview_controls: bool,
    loop_playback: bool,
    frame_separator: Option<&str>,
    clear_each_frame: bool,
    hide_cursor: bool,
    randomize_on_start: bool,
) -> Result<RuntimeAnimationConfig> {
    let frame_count = frames.unwrap_or(30);
    if frame_count == 0 {
        bail!("`--frames` must be greater than 0");
    }
    if fps == Some(0) {
        bail!("`--fps` must be greater than 0");
    }

    let effective_hide_cursor = hide_cursor || preview;
    Ok(plan_animation_config(
        frame_count,
        fps,
        settings.max_fps,
        execute_target,
        frame_separator.unwrap_or_else(|| default_animation_frame_separator(execute_target)),
        clear_each_frame,
        preview,
        loop_playback,
        preview_controls,
        effective_hide_cursor,
        randomize_on_start,
    ))
}

fn default_animation_frame_separator(execute_target: bool) -> &'static str {
    if execute_target { "" } else { "\n" }
}

fn playback_scenes_for_animation(
    template: &PlaySceneTemplate,
    animation_config: &RuntimeAnimationConfig,
    state: &PreviewRandomizedState,
) -> Vec<RenderScene> {
    (0..usize::from(animation_config.frame_count))
        .map(|phase| {
            template.scene_for_phase_with_overrides(
                phase + state.phase_offset,
                state.motion_actions.as_deref(),
            )
        })
        .collect()
}

#[derive(Debug, Clone, Default)]
struct PreviewRandomizedState {
    phase_offset: usize,
    motion_actions: Option<Vec<ActionMotionSpec>>,
}

#[derive(Debug, Clone)]
struct PreviewRandomizer {
    state: u64,
}

impl PreviewRandomizer {
    fn new(seed: u64) -> Self {
        let state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state }
    }

    fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.state >> 32) as u32
    }

    fn range_inclusive(&mut self, min: usize, max: usize) -> usize {
        if min >= max {
            return min;
        }
        min + (self.next_u32() as usize % (max - min + 1))
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.range_inclusive(0, n.saturating_sub(1)) == 0
    }

    fn next_state(
        &mut self,
        animation_config: &RuntimeAnimationConfig,
        profile: Option<&RandomizerProfile>,
    ) -> PreviewRandomizedState {
        match profile {
            Some(profile) => self.next_state_from_profile(profile),
            None => self.next_state_builtin(animation_config),
        }
    }

    fn next_state_builtin(
        &mut self,
        animation_config: &RuntimeAnimationConfig,
    ) -> PreviewRandomizedState {
        let phase_span = usize::from(animation_config.frame_count.max(1)).saturating_mul(4);
        let phase_offset = self.range_inclusive(1, phase_span.max(1));
        let mut motion_actions = Vec::new();
        let kinds = [
            MotionActionKind::Shift(MotionDirection::Left),
            MotionActionKind::Shift(MotionDirection::Right),
            MotionActionKind::Shift(MotionDirection::Up),
            MotionActionKind::Shift(MotionDirection::Down),
            MotionActionKind::BounceHorizontal,
            MotionActionKind::BounceVertical,
            MotionActionKind::Blink,
            MotionActionKind::WaveHorizontal,
        ];
        for kind in kinds {
            if self.one_in(2) {
                motion_actions.push(ActionMotionSpec {
                    kind,
                    interval: self.range_inclusive(1, 4),
                    start: self.range_inclusive(0, 8),
                    duration: if self.one_in(2) {
                        Some(self.range_inclusive(1, 12))
                    } else {
                        None
                    },
                });
            }
        }
        if motion_actions.is_empty() {
            motion_actions.push(ActionMotionSpec {
                kind: MotionActionKind::Shift(MotionDirection::Left),
                interval: 1,
                start: 0,
                duration: None,
            });
        }
        PreviewRandomizedState {
            phase_offset,
            motion_actions: Some(motion_actions),
        }
    }

    fn next_state_from_profile(&mut self, profile: &RandomizerProfile) -> PreviewRandomizedState {
        let phase_offset = self.range_inclusive(
            profile.phase_offset_range.min.into(),
            profile.phase_offset_range.max.into(),
        );
        let action_count = self
            .range_inclusive(
                profile.action_count_range.min.into(),
                profile.action_count_range.max.into(),
            )
            .max(1);
        let mut pool = profile.action_pool.iter().copied().collect::<Vec<_>>();
        // Simple shuffle by swapping using PRNG; deterministic and bounded.
        for index in 0..pool.len().saturating_sub(1) {
            let swap_with = index + (self.next_u32() as usize % (pool.len() - index));
            pool.swap(index, swap_with);
        }
        let mut motion_actions = Vec::new();
        for kind in pool.into_iter().take(action_count) {
            motion_actions.push(ActionMotionSpec {
                kind: motion_action_kind_from_profile(kind),
                interval: self
                    .range_inclusive(
                        profile.interval_range.min.into(),
                        profile.interval_range.max.into(),
                    )
                    .max(1),
                start: self.range_inclusive(
                    profile.start_range.min.into(),
                    profile.start_range.max.into(),
                ),
                duration: if profile.duration_optional && self.one_in(2) {
                    None
                } else {
                    Some(
                        self.range_inclusive(
                            profile.duration_range.min.into(),
                            profile.duration_range.max.into(),
                        )
                        .max(1),
                    )
                },
            });
        }
        if motion_actions.is_empty() {
            motion_actions.push(ActionMotionSpec {
                kind: MotionActionKind::Shift(MotionDirection::Left),
                interval: 1,
                start: 0,
                duration: None,
            });
        }
        PreviewRandomizedState {
            phase_offset,
            motion_actions: Some(motion_actions),
        }
    }
}

fn randomizer_seed_from_playback(template: &PlaySceneTemplate) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in template.seed_material().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}

fn resolve_randomizer_profile_for_play(
    selected: Option<&str>,
    object_catalog: &pal_core::ObjectCatalog,
) -> Result<Option<RandomizerProfile>> {
    let Some(name) = selected else {
        return Ok(None);
    };
    Ok(Some(get_randomizer_profile(object_catalog, name)?.clone()))
}

fn parse_u16_range(value: &str) -> Result<U16Range> {
    let trimmed = value.trim();
    if let Some((left, right)) = trimmed.split_once("..") {
        let min = left.trim().parse::<u16>().map_err(|_| {
            anyhow::anyhow!("invalid range `{value}`; expected N or MIN..MAX with u16 values")
        })?;
        let max = right.trim().parse::<u16>().map_err(|_| {
            anyhow::anyhow!("invalid range `{value}`; expected N or MIN..MAX with u16 values")
        })?;
        Ok(U16Range { min, max })
    } else {
        let num = trimmed.parse::<u16>().map_err(|_| {
            anyhow::anyhow!("invalid range `{value}`; expected N or MIN..MAX with u16 values")
        })?;
        Ok(U16Range { min: num, max: num })
    }
}

fn parse_randomizer_action_kind(value: &str) -> Result<RandomizerActionKind> {
    match value.trim() {
        "shift-left" => Ok(RandomizerActionKind::ShiftLeft),
        "shift-right" => Ok(RandomizerActionKind::ShiftRight),
        "shift-up" => Ok(RandomizerActionKind::ShiftUp),
        "shift-down" => Ok(RandomizerActionKind::ShiftDown),
        "bounce-horizontal" => Ok(RandomizerActionKind::BounceHorizontal),
        "bounce-vertical" => Ok(RandomizerActionKind::BounceVertical),
        "blink" => Ok(RandomizerActionKind::Blink),
        "wave-horizontal" => Ok(RandomizerActionKind::WaveHorizontal),
        other => bail!(
            "unsupported randomizer action `{other}`; expected shift-left|shift-right|shift-up|shift-down|bounce-horizontal|bounce-vertical|blink|wave-horizontal"
        ),
    }
}

fn motion_action_kind_from_profile(kind: RandomizerActionKind) -> MotionActionKind {
    match kind {
        RandomizerActionKind::ShiftLeft => MotionActionKind::Shift(MotionDirection::Left),
        RandomizerActionKind::ShiftRight => MotionActionKind::Shift(MotionDirection::Right),
        RandomizerActionKind::ShiftUp => MotionActionKind::Shift(MotionDirection::Up),
        RandomizerActionKind::ShiftDown => MotionActionKind::Shift(MotionDirection::Down),
        RandomizerActionKind::BounceHorizontal => MotionActionKind::BounceHorizontal,
        RandomizerActionKind::BounceVertical => MotionActionKind::BounceVertical,
        RandomizerActionKind::Blink => MotionActionKind::Blink,
        RandomizerActionKind::WaveHorizontal => MotionActionKind::WaveHorizontal,
    }
}

fn render_scene_debug_plan(scene: &RenderScene, execute_target: bool) -> Result<String> {
    let runtime_plan = plan_scene_for_target_execution(scene, execute_target);
    let frames = scene
        .frames
        .iter()
        .zip(runtime_plan.frames.iter())
        .map(|(frame, runtime_frame)| {
            json!({
                "output_preview": runtime_frame.output_preview,
                "execution_output_preview": runtime_frame.output,
                "target": {
                    "anchor": anchor_name(&runtime_frame.target_area.anchor),
                    "offset": runtime_frame.target_area.offset,
                    "width_mode": width_mode_name(&runtime_frame.target_area.width_mode),
                    "height_mode": height_mode_name(&runtime_frame.target_area.height_mode),
                    "clip_policy": clip_policy_name(&runtime_frame.target_area.clip_policy),
                },
                "cursor_execution": cursor_action_name(&runtime_frame.cursor_action),
                "clear_plan": clear_policy_name(&runtime_frame.requested_clear_policy),
                "clear_execution": clear_action_name(&runtime_frame.clear_action),
                "restore_plan": runtime_frame.requested_restore.as_ref().map(|restore| {
                    json!({
                        "policy": format!("{:?}", restore.policy),
                        "mode": format!("{:?}", restore.mode),
                    })
                }),
                "restore_execution": restore_action_name(&runtime_frame.restore_action),
                "deferred_execution_notes": runtime_frame.deferred_execution_notes,
                "overflow": overflow_summary_json(frame),
            })
        })
        .collect::<Vec<_>>();

    Ok(serde_json::to_string_pretty(&json!({
        "output_preview": runtime_plan.output_preview,
        "execute_target": execute_target,
        "execution_output_preview": runtime_plan.output,
        "deferred_execution_notes": runtime_plan.deferred_execution_notes,
        "frames": frames,
    }))?)
}

fn render_animation_debug_plan(
    scenes: &[RenderScene],
    animation_config: &RuntimeAnimationConfig,
    randomizer_profile: Option<&RandomizerProfile>,
) -> Result<String> {
    let animation_output = execute_scene_frames(scenes, animation_config);
    let mut frame_plans = Vec::with_capacity(scenes.len());
    for (index, scene) in scenes.iter().enumerate() {
        let frame_plan = render_scene_debug_plan(scene, animation_config.execute_target)?;
        let mut frame_plan_json = serde_json::from_str::<serde_json::Value>(&frame_plan)?;
        if let Some(frame_object) = frame_plan_json.as_object_mut() {
            frame_object.insert(
                "forced_clear_screen".to_string(),
                json!(animation_output.forced_clear_screen_frames[index]),
            );
            frame_object.insert(
                "frame_separator_before".to_string(),
                json!(if index == 0 {
                    ""
                } else {
                    animation_config.frame_separator.as_str()
                }),
            );
        }
        frame_plans.push(frame_plan_json);
    }

    let clear_executes_per_frame = frame_plans.iter().enumerate().all(|(index, scene_plan)| {
        animation_output.forced_clear_screen_frames[index]
            || scene_plan["frames"].as_array().is_some_and(|frames| {
                frames
                    .iter()
                    .all(|frame| frame["clear_execution"] != "none")
            })
    });
    let reposition_executes_per_frame = frame_plans.iter().all(|scene_plan| {
        scene_plan["frames"].as_array().is_some_and(|frames| {
            frames.iter().all(|frame| {
                let cursor_execution = frame["cursor_execution"].as_str().unwrap_or_default();
                cursor_execution != "none" && !cursor_execution.starts_with("deferred(")
            })
        })
    });

    Ok(serde_json::to_string_pretty(&json!({
        "animate": true,
        "requested_fps": animation_config.requested_fps,
        "effective_fps": animation_config.effective_fps,
        "max_fps": animation_config.max_fps,
        "fps_cap_source": if animation_config.fps_capped_by_settings_max { serde_json::Value::String("settings.max_fps".to_string()) } else { serde_json::Value::Null },
        "frame_count": animation_config.frame_count,
        "execute_target": animation_config.execute_target,
        "preview_requested": animation_config.preview_requested,
        "preview_controls_enabled": animation_config.preview_controls_enabled,
        "supported_keys": if animation_config.preview_controls_enabled {
            json!(["q", "Esc", "Ctrl+C", "Space", "r"])
        } else {
            serde_json::Value::Null
        },
        "randomizer_enabled": animation_config.randomizer_enabled,
        "randomize_on_start": animation_config.randomize_on_start,
        "randomizer_profile": randomizer_profile.map(|profile| profile.name.as_str()),
        "supported_randomized_fields": if animation_config.randomizer_enabled {
            json!(["color_phase_offset", "motion_actions", "interval", "start", "duration"])
        } else {
            serde_json::Value::Null
        },
        "loop_requested": animation_config.loop_requested,
        "loop_effective": animation_config.loop_effective,
        "stop_condition": if animation_config.loop_effective {
            if animation_config.preview_controls_enabled {
                "quit_key_or_ctrl_c"
            } else {
                "key_press"
            }
        } else if animation_config.preview_requested {
            if animation_config.preview_controls_enabled {
                "frame_count_or_quit_key_or_ctrl_c"
            } else {
                "frame_count_or_key_press"
            }
        } else {
            "frame_count"
        },
        "raw_mode_required": animation_config.raw_mode_required,
        "stop_on_key_enabled": animation_config.stop_on_key_enabled,
        "hide_cursor": animation_config.hide_cursor,
        "frame_separator": animation_config.frame_separator,
        "clear_each_frame_requested": animation_config.clear_each_frame,
        "clear_each_frame_effective": animation_config.clear_each_frame_effective,
        "clear_executes_per_frame": clear_executes_per_frame,
        "reposition_executes_per_frame": reposition_executes_per_frame,
        "frames": frame_plans,
    }))?)
}

fn overflow_summary_json(frame: &pal_render::RenderFrame) -> serde_json::Value {
    if frame.overflow_mode.is_none() && frame.overflow_applications.is_empty() {
        serde_json::Value::Null
    } else {
        json!({
            "mode": frame.overflow_mode.as_ref().map(|mode| format!("{:?}", mode)),
            "application_count": frame.overflow_applications.len(),
        })
    }
}

fn anchor_name(anchor: &Anchor) -> &'static str {
    match anchor {
        Anchor::Top => "top",
        Anchor::Prompt => "prompt",
        Anchor::Cursor => "cursor",
    }
}

fn width_mode_name(width_mode: &WidthMode) -> String {
    match width_mode {
        WidthMode::Full => "full".to_string(),
        WidthMode::Columns(columns) => format!("columns({columns})"),
        WidthMode::Range { left, width } => format!("range(left={left}, width={width})"),
    }
}

fn height_mode_name(height_mode: &HeightMode) -> String {
    match height_mode {
        HeightMode::Auto => "auto".to_string(),
        HeightMode::Lines(lines) => format!("lines({lines})"),
        HeightMode::Range { top, height } => format!("range(top={top}, height={height})"),
    }
}

fn clip_policy_name(clip_policy: &ClipPolicy) -> &'static str {
    match clip_policy {
        ClipPolicy::Clip => "clip",
        ClipPolicy::Overflow => "overflow",
    }
}

fn clear_policy_name(clear_policy: &ClearPolicy) -> String {
    match clear_policy {
        ClearPolicy::None => "none".to_string(),
        ClearPolicy::ClearRect => "clear_rect".to_string(),
        ClearPolicy::ClearAbovePrompt(lines) => format!("clear_above_prompt({lines})"),
        ClearPolicy::ClearScreen => "clear_screen".to_string(),
    }
}

fn cursor_action_name(cursor_action: &RuntimeCursorAction) -> String {
    match cursor_action {
        RuntimeCursorAction::None => "none".to_string(),
        RuntimeCursorAction::ExecutedTop { row, offset } => {
            format!("executed_top(row={row}, offset={offset})")
        }
        RuntimeCursorAction::ExecutedRelative { offset } => {
            format!("executed_relative(offset={offset})")
        }
        RuntimeCursorAction::Deferred { reason } => format!("deferred({reason})"),
    }
}

fn clear_action_name(clear_action: &RuntimeClearAction) -> String {
    match clear_action {
        RuntimeClearAction::None => "none".to_string(),
        RuntimeClearAction::ExecutedClearScreen => "executed_clear_screen".to_string(),
        RuntimeClearAction::ExecutedClearRect { lines } => {
            format!("executed_clear_rect(lines={lines})")
        }
        RuntimeClearAction::Deferred(policy) => format!("deferred({policy:?})"),
    }
}

fn restore_action_name(restore_action: &RuntimeRestoreAction) -> String {
    match restore_action {
        RuntimeRestoreAction::None => "none".to_string(),
        RuntimeRestoreAction::Deferred(request) => {
            format!("deferred({:?}/{:?})", request.policy, request.mode)
        }
    }
}

fn build_play_scene_template(
    text: &str,
    style: &ResolvedColorPackStyle,
    tier: CapabilityTierName,
    cycle_sequences: bool,
) -> PlaySceneTemplate {
    let placement = RenderPlacement::from(&RenderTarget::default());
    let macros = MacroTable::new();
    let replacements = PlaceholderValueTable::new();

    if let Ok(document) = parse_v0(text, &pal_core::ParserOptions::new(&macros)) {
        let materialized =
            materialize_replacements(&document, &replacements, &MaterializationOptions::default());
        if materialized.output_lines.join("\n") == text {
            return PlaySceneTemplate {
                source: PlaySceneSource::Materialized(materialized),
                placement,
                tier,
                fg_sequence: style.fg_sequence.clone(),
                bg_sequence: style.bg_sequence.clone(),
                cycle_sequences,
                motion_actions: Vec::new(),
                uniform_grid_target: None,
            };
        }
    }

    PlaySceneTemplate {
        source: PlaySceneSource::DirectText(text.to_string()),
        placement,
        tier,
        fg_sequence: style.fg_sequence.clone(),
        bg_sequence: style.bg_sequence.clone(),
        cycle_sequences,
        motion_actions: Vec::new(),
        uniform_grid_target: None,
    }
}

fn build_text_object_scene_template(
    name: &str,
    object_catalog: &pal_core::ObjectCatalog,
    tier: CapabilityTierName,
    cycle_sequences: bool,
) -> Result<PlaySceneTemplate> {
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
    // unsupported actions, spawn rules, and animation semantics are preserved in persistence
    // but not executed by one-shot play yet.
    Ok(PlaySceneTemplate {
        source: PlaySceneSource::Materialized(materialized),
        placement,
        tier,
        fg_sequence: style.fg_sequence,
        bg_sequence: style.bg_sequence,
        cycle_sequences,
        motion_actions: extract_motion_actions(&text_object.actions),
        uniform_grid_target: text_object.uniform_grid_target.clone(),
    })
}

fn parse_shift_action(action: &str) -> Result<Action> {
    let parts = action.split(':').map(str::trim).collect::<Vec<_>>();
    if parts.is_empty() || parts.len() > 4 {
        bail!(
            "invalid action `{action}`; expected shift-left, shift-left:interval, shift-left:interval:start, or shift-left:interval:start:duration"
        );
    }
    let kind_raw = parts[0];

    let kind = match kind_raw {
        "shift-left" => "shift_left",
        "shift-right" => "shift_right",
        "shift-up" => "shift_up",
        "shift-down" => "shift_down",
        "bounce-horizontal" => "bounce_horizontal",
        "bounce-vertical" => "bounce_vertical",
        "blink" => "blink",
        "wave-horizontal" => "wave_horizontal",
        other => {
            bail!(
                "unsupported action `{other}`; expected shift-left|shift-right|shift-up|shift-down|bounce-horizontal|bounce-vertical|blink|wave-horizontal with optional :interval:start:duration"
            );
        }
    };

    let interval = match parts.get(1).copied() {
        Some(raw) => {
            let parsed = raw.parse::<usize>().map_err(|_| {
                anyhow::anyhow!("invalid action interval `{raw}`; expected a positive integer")
            })?;
            if parsed == 0 {
                bail!("invalid action interval `0`; expected a positive integer");
            }
            parsed
        }
        None => 1,
    };
    let start = match parts.get(2).copied() {
        Some(raw) => raw.parse::<usize>().map_err(|_| {
            anyhow::anyhow!("invalid action start `{raw}`; expected a non-negative integer")
        })?,
        None => 0,
    };
    let duration = match parts.get(3).copied() {
        Some(raw) => {
            let parsed = raw.parse::<usize>().map_err(|_| {
                anyhow::anyhow!("invalid action duration `{raw}`; expected a positive integer")
            })?;
            if parsed == 0 {
                bail!("invalid action duration `0`; expected a positive integer");
            }
            Some(parsed)
        }
        None => None,
    };

    let mut params = BTreeMap::new();
    if interval != 1 {
        params.insert("frame_interval".to_string(), interval.to_string());
    }
    if start != 0 {
        params.insert("frame_start".to_string(), start.to_string());
    }
    if let Some(duration) = duration {
        params.insert("frame_duration".to_string(), duration.to_string());
    }

    Ok(Action {
        id: format!("{kind}-{interval}-{start}-{}", duration.unwrap_or(0)),
        kind: ActionKind::Custom(kind.to_string()),
        start_at_ms: None,
        duration_ms: None,
        easing: None,
        params,
        requires_representation: RepresentationRequirement::SegmentGrid,
    })
}

fn parse_uniform_grid_target(
    grid: Option<&str>,
    cell: Option<&str>,
) -> Result<Option<UniformGridTarget>> {
    match (grid, cell) {
        (None, None) => Ok(None),
        (Some(_), None) | (None, Some(_)) => {
            bail!("`--grid` and `--cell` must be provided together");
        }
        (Some(grid_raw), Some(cell_raw)) => {
            let (rows_raw, cols_raw) = grid_raw
                .split_once('x')
                .ok_or_else(|| anyhow::anyhow!("invalid grid `{grid_raw}`; expected ROWSxCOLS"))?;
            let rows = rows_raw
                .trim()
                .parse::<u16>()
                .map_err(|_| anyhow::anyhow!("invalid grid rows `{rows_raw}`; expected > 0"))?;
            let cols = cols_raw
                .trim()
                .parse::<u16>()
                .map_err(|_| anyhow::anyhow!("invalid grid cols `{cols_raw}`; expected > 0"))?;
            if rows == 0 || cols == 0 {
                bail!("invalid grid `{grid_raw}`; rows and cols must be > 0");
            }

            let (cell_row_raw, cell_col_raw) = cell_raw
                .split_once(',')
                .ok_or_else(|| anyhow::anyhow!("invalid cell `{cell_raw}`; expected ROW,COL"))?;
            let cell_row = cell_row_raw
                .trim()
                .parse::<u16>()
                .map_err(|_| anyhow::anyhow!("invalid cell row `{cell_row_raw}`; expected >= 0"))?;
            let cell_col = cell_col_raw
                .trim()
                .parse::<u16>()
                .map_err(|_| anyhow::anyhow!("invalid cell col `{cell_col_raw}`; expected >= 0"))?;
            if cell_row >= rows || cell_col >= cols {
                bail!(
                    "invalid cell `{cell_raw}` for grid `{grid_raw}`; expected row < {rows} and col < {cols}"
                );
            }

            Ok(Some(UniformGridTarget {
                rows,
                cols,
                cell_row,
                cell_col,
            }))
        }
    }
}

#[cfg(test)]
fn build_play_scene(
    text: &str,
    style: &ResolvedColorPackStyle,
    tier: CapabilityTierName,
    cycle_sequences: bool,
) -> RenderScene {
    build_play_scene_template(text, style, tier, cycle_sequences).scene()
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

fn minimal_text_object(
    name: &str,
    text: &str,
    colorpack_ref: &str,
    actions: &[String],
    uniform_grid_target: Option<UniformGridTarget>,
) -> Result<TextObject> {
    let parsed_actions = actions
        .iter()
        .map(|action| parse_shift_action(action))
        .collect::<Result<Vec<_>>>()?;

    Ok(TextObject {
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
        uniform_grid_target,
        overflow_policy: pal_core::OverflowMode::Clip,
        render_policy: pal_core::RenderPolicy::default(),
        run_spec: None,
        spawn_rules: Vec::new(),
        actions: parsed_actions,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};
    use std::time::{SystemTime, UNIX_EPOCH};

    use clap::Parser;
    use pal_core::{
        Action, ActionKind, Anchor, CapabilityTierName, ClearPolicy, ClipPolicy, ColorOrClear,
        ColorPack, ColorPackRef, ColorPackSelectionPolicy, Easing, HeightMode, InterruptPolicy,
        OverflowMode, Palette, PromptPlacement, RandomizerActionKind, RandomizerProfile,
        RenderPolicy, RenderTarget, RepresentationRequirement, ResolvedColorPackStyle, RestoreMode,
        RunSpec, ScopeBinding, Settings, SpawnRule, TextObject, U16Range, UniformGridTarget,
        WidthMode, read_object_catalog, read_settings, write_object_catalog, write_settings,
    };

    use super::{
        Cli, Command, PaletteCommand, PaletteSelectionAction, PaletteWizardAction,
        PreviewRandomizer, RootWizardAction, TextCommand, build_play_scene,
        interpret_palette_selection_input, interpret_palette_wizard_input,
        interpret_root_wizard_input, run_cli_with_io, run_color_pack_wizard_session,
        run_palette_wizard_session, run_root_wizard_session, run_text_wizard_session, run_with_in,
    };
    use pal_render::{StaticRenderSpec, render_static_text};
    use pal_runtime::{
        ProjectPaths, initialize_workspace, plan_animation_config, serialize_scene_once,
    };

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

        let result = with_initialized_test_env(&cwd, test);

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

    fn with_initialized_test_env<T>(cwd: &Path, test: impl FnOnce(&Path) -> T) -> T {
        let paths = ProjectPaths::from_cwd(cwd).expect("paths");
        initialize_workspace(&paths).expect("init workspace");
        test(cwd)
    }

    fn with_raw_test_env<T>(name: &str, test: impl FnOnce(&Path) -> T) -> T {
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

    fn clear_test_palettes(cwd: &Path) {
        let paths = ProjectPaths::from_cwd(cwd).expect("paths");
        let mut object_catalog =
            read_object_catalog(&paths.objects_file).expect("read object catalog");
        object_catalog.palettes.clear();
        write_object_catalog(&paths.objects_file, &object_catalog).expect("write object catalog");
    }

    fn clear_test_colorpacks(cwd: &Path) {
        let paths = ProjectPaths::from_cwd(cwd).expect("paths");
        let mut object_catalog =
            read_object_catalog(&paths.objects_file).expect("read object catalog");
        object_catalog.color_packs.clear();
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
            uniform_grid_target: None,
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
    fn init_bootstraps_playable_default_catalog() {
        with_raw_test_env("init-default-playable", |cwd| {
            let init_output = run_args(&["pal", "init"], cwd).expect("init command");
            assert_eq!(init_output.len(), 3);
            assert!(init_output.iter().all(|line| line.starts_with("created ")));

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Full),
                    ..pal_core::Settings::default()
                },
            )
            .expect("write settings");

            let palette_output = run_args(&["pal", "palette", "list"], cwd).expect("list palettes");
            let colorpack_output =
                run_args(&["pal", "colorpack", "list"], cwd).expect("list colorpacks");
            let text_output = run_args(&["pal", "text", "list"], cwd).expect("list text objects");
            let play_output = run_args(&["pal", "play", "hello"], cwd).expect("play default text");

            assert_eq!(palette_output, vec!["default"]);
            assert_eq!(colorpack_output, vec!["default"]);
            assert_eq!(text_output, vec!["hello"]);
            assert_eq!(play_output, vec!["\u{1b}[38;2;17;34;51mHello\u{1b}[0m"]);
        });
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
    fn palette_wizard_selects_colors_by_key() {
        with_test_env("palette-wizard-selects", |cwd| {
            let mut output = Vec::new();
            run_palette_wizard_session(cwd, std::io::Cursor::new("1\n2\nq\n"), &mut output)
                .expect("palette wizard should exit cleanly");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("Added #FF0000"));
            assert!(rendered.contains("Current sequence: [#FF0000, #00FF00]"));
        });
    }

    #[test]
    fn palette_wizard_adds_clear_entry() {
        with_test_env("palette-wizard-clear", |cwd| {
            let mut output = Vec::new();
            run_palette_wizard_session(cwd, std::io::Cursor::new("x\nq\n"), &mut output)
                .expect("palette wizard should exit cleanly");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("Added X"));
            assert!(rendered.contains("Current sequence: [X]"));
        });
    }

    #[test]
    fn palette_wizard_saves_palette() {
        with_test_env("palette-wizard-save", |cwd| {
            let mut output = Vec::new();
            run_palette_wizard_session(cwd, std::io::Cursor::new("1\ns\nsunset\n"), &mut output)
                .expect("palette wizard should save");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("saved palette sunset"));

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            let palette = object_catalog
                .palettes
                .iter()
                .find(|palette| palette.name == "sunset")
                .expect("saved palette exists");
            assert_eq!(
                palette.fg_sequence,
                Some(vec![ColorOrClear::Rgb(255, 0, 0)])
            );
            assert_eq!(palette.bg_sequence, None);
        });
    }

    #[test]
    fn wizard_colors_command_runs_palette_wizard_flow() {
        with_test_env("palette-wizard-command", |cwd| {
            let cli = Cli::try_parse_from(["pal", "wizard", "colors"]).expect("cli should parse");
            let mut output = Vec::new();

            run_cli_with_io(cli, cwd, std::io::Cursor::new("1\ns\nruby\n"), &mut output)
                .expect("wizard colors command should run");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("saved palette ruby"));

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            assert!(
                object_catalog
                    .palettes
                    .iter()
                    .any(|palette| palette.name == "ruby")
            );
        });
    }

    #[test]
    fn colorpack_wizard_fg_only_save() {
        with_test_env("colorpack-wizard-fg-only", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
            let mut output = Vec::new();
            run_color_pack_wizard_session(
                cwd,
                std::io::Cursor::new("2\n0\nwarmpack\n"),
                &mut output,
            )
            .expect("colorpack wizard should save fg-only");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("saved colorpack warmpack"));

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            let color_pack = object_catalog
                .color_packs
                .iter()
                .find(|color_pack| color_pack.name == "warmpack")
                .expect("saved colorpack exists");
            assert_eq!(color_pack.fg_palette_ref.as_deref(), Some("warm"));
            assert_eq!(color_pack.bg_palette_ref, None);
        });
    }

    #[test]
    fn colorpack_wizard_bg_only_save() {
        with_test_env("colorpack-wizard-bg-only", |cwd| {
            run_args(&["pal", "palette", "save", "cool", "--bg", "1,2,3"], cwd)
                .expect("save cool palette");
            let mut output = Vec::new();
            run_color_pack_wizard_session(
                cwd,
                std::io::Cursor::new("0\n1\ncoolpack\n"),
                &mut output,
            )
            .expect("colorpack wizard should save bg-only");

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            let color_pack = object_catalog
                .color_packs
                .iter()
                .find(|color_pack| color_pack.name == "coolpack")
                .expect("saved colorpack exists");
            assert_eq!(color_pack.fg_palette_ref, None);
            assert_eq!(color_pack.bg_palette_ref.as_deref(), Some("cool"));
        });
    }

    #[test]
    fn colorpack_wizard_fg_and_bg_save() {
        with_test_env("colorpack-wizard-fg-bg", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
            run_args(&["pal", "palette", "save", "cool", "--bg", "1,2,3"], cwd)
                .expect("save cool palette");
            let mut output = Vec::new();
            run_color_pack_wizard_session(
                cwd,
                std::io::Cursor::new("3\n1\nduopack\n"),
                &mut output,
            )
            .expect("colorpack wizard should save fg+bg");

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            let color_pack = object_catalog
                .color_packs
                .iter()
                .find(|color_pack| color_pack.name == "duopack")
                .expect("saved colorpack exists");
            assert_eq!(color_pack.fg_palette_ref.as_deref(), Some("warm"));
            assert_eq!(color_pack.bg_palette_ref.as_deref(), Some("cool"));
        });
    }

    #[test]
    fn colorpack_wizard_refuses_both_skipped_and_retries() {
        with_test_env("colorpack-wizard-both-skipped", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
            let mut output = Vec::new();
            run_color_pack_wizard_session(
                cwd,
                std::io::Cursor::new("0\n0\n2\n0\nretry-pack\n"),
                &mut output,
            )
            .expect("colorpack wizard should retry then save");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("Select at least one palette source"));
            assert!(rendered.contains("saved colorpack retry-pack"));
        });
    }

    #[test]
    fn colorpack_wizard_cancel_does_not_write() {
        with_test_env("colorpack-wizard-cancel", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
            let mut output = Vec::new();
            run_color_pack_wizard_session(cwd, std::io::Cursor::new("q\n"), &mut output)
                .expect("colorpack wizard should cancel");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("ColorPack wizard cancelled"));

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            assert!(
                object_catalog
                    .color_packs
                    .iter()
                    .all(|color_pack| color_pack.name != "warmpack")
            );
        });
    }

    #[test]
    fn colorpack_wizard_empty_palette_catalog_is_clear() {
        with_test_env("colorpack-wizard-empty", |cwd| {
            clear_test_palettes(cwd);
            let mut output = Vec::new();
            run_color_pack_wizard_session(cwd, std::io::Cursor::new("q\n"), &mut output)
                .expect("empty palette catalog should be handled");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("No palettes available."));
        });
    }

    #[test]
    fn wizard_colorpack_command_runs_colorpack_wizard_flow() {
        with_test_env("colorpack-wizard-command", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
            let cli =
                Cli::try_parse_from(["pal", "wizard", "colorpack"]).expect("cli should parse");
            let mut output = Vec::new();

            run_cli_with_io(
                cli,
                cwd,
                std::io::Cursor::new("2\n0\nwizardpack\n"),
                &mut output,
            )
            .expect("wizard colorpack command should run");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("saved colorpack wizardpack"));
        });
    }

    #[test]
    fn text_wizard_creates_playable_textobject_end_to_end() {
        with_test_env("text-wizard-end-to-end", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Full),
                    ..pal_core::Settings::default()
                },
            )
            .expect("write settings");

            let palette_cli =
                Cli::try_parse_from(["pal", "wizard", "colors"]).expect("cli should parse");
            run_cli_with_io(
                palette_cli,
                cwd,
                std::io::Cursor::new("1\ns\nviolet\n"),
                Vec::new(),
            )
            .expect("palette wizard should run");

            let colorpack_cli =
                Cli::try_parse_from(["pal", "wizard", "colorpack"]).expect("cli should parse");
            run_cli_with_io(
                colorpack_cli,
                cwd,
                std::io::Cursor::new("2\n0\nvioletpack\n"),
                Vec::new(),
            )
            .expect("colorpack wizard should run");

            let text_cli =
                Cli::try_parse_from(["pal", "wizard", "text"]).expect("cli should parse");
            let mut text_output = Vec::new();
            run_cli_with_io(
                text_cli,
                cwd,
                std::io::Cursor::new("greet\nHello wizard\n2\n"),
                &mut text_output,
            )
            .expect("text wizard should run");

            let rendered = String::from_utf8(text_output).expect("utf8 output");
            assert!(rendered.contains("saved text object greet"));

            let play_output = run_args(&["pal", "play", "greet"], cwd).expect("play text object");
            assert_eq!(
                play_output,
                vec!["\u{1b}[38;2;255;0;0mHello wizard\u{1b}[0m"]
            );
        });
    }

    #[test]
    fn text_wizard_cancel_at_name_does_not_write() {
        with_test_env("text-wizard-cancel-name", |cwd| {
            let mut output = Vec::new();
            run_text_wizard_session(cwd, std::io::Cursor::new("q\n"), &mut output)
                .expect("text wizard should cancel");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(
                rendered.contains("No colorpacks available.")
                    || rendered.contains("TextObject wizard cancelled")
            );

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            assert!(
                object_catalog
                    .text_objects
                    .iter()
                    .all(|text_object| text_object.name != "greet")
            );
        });
    }

    #[test]
    fn text_wizard_cancel_at_text_does_not_write() {
        with_test_env("text-wizard-cancel-text", |cwd| {
            let mut output = Vec::new();
            run_text_wizard_session(cwd, std::io::Cursor::new("greet\nq\n"), &mut output)
                .expect("text wizard should cancel");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("TextObject wizard cancelled"));

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            assert!(
                object_catalog
                    .text_objects
                    .iter()
                    .all(|text_object| text_object.name != "greet")
            );
        });
    }

    #[test]
    fn text_wizard_cancel_at_colorpack_does_not_write() {
        with_test_env("text-wizard-cancel-colorpack", |cwd| {
            let mut output = Vec::new();
            run_text_wizard_session(cwd, std::io::Cursor::new("greet\nHello\nq\n"), &mut output)
                .expect("text wizard should cancel");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("TextObject wizard cancelled"));

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            assert!(
                object_catalog
                    .text_objects
                    .iter()
                    .all(|text_object| text_object.name != "greet")
            );
        });
    }

    #[test]
    fn text_wizard_invalid_colorpack_key_retries() {
        with_test_env("text-wizard-invalid-colorpack", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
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

            let mut output = Vec::new();
            run_text_wizard_session(
                cwd,
                std::io::Cursor::new("greet\nHello\nz\n2\n"),
                &mut output,
            )
            .expect("text wizard should retry then save");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("Invalid input"));
            assert!(rendered.contains("saved text object greet"));
        });
    }

    #[test]
    fn text_wizard_empty_colorpack_catalog_is_clear() {
        with_test_env("text-wizard-empty-colorpacks", |cwd| {
            clear_test_colorpacks(cwd);
            let mut output = Vec::new();
            run_text_wizard_session(cwd, std::io::Cursor::new("q\n"), &mut output)
                .expect("empty colorpack catalog should be handled");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("No colorpacks available."));
        });
    }

    #[test]
    fn wizard_text_command_runs_text_wizard_flow() {
        with_test_env("text-wizard-command", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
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
            let cli = Cli::try_parse_from(["pal", "wizard", "text"]).expect("cli should parse");
            let mut output = Vec::new();

            run_cli_with_io(
                cli,
                cwd,
                std::io::Cursor::new("greet\nHello\n2\n"),
                &mut output,
            )
            .expect("wizard text command should run");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("saved text object greet"));
        });
    }

    #[test]
    fn palette_wizard_cancel_does_not_write() {
        with_test_env("palette-wizard-cancel", |cwd| {
            let mut output = Vec::new();
            run_palette_wizard_session(cwd, std::io::Cursor::new("1\nq\n"), &mut output)
                .expect("palette wizard should cancel");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("Palette wizard cancelled"));

            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            let object_catalog =
                read_object_catalog(&paths.objects_file).expect("read object catalog");
            assert!(
                object_catalog
                    .palettes
                    .iter()
                    .all(|palette| palette.name != "sunset")
            );
        });
    }

    #[test]
    fn palette_wizard_invalid_input_retries_clearly() {
        with_test_env("palette-wizard-invalid", |cwd| {
            let mut output = Vec::new();
            run_palette_wizard_session(cwd, std::io::Cursor::new("z\nq\n"), &mut output)
                .expect("palette wizard should retry then cancel");

            let rendered = String::from_utf8(output).expect("utf8 output");
            assert!(rendered.contains("Invalid input"));
            assert!(rendered.contains("Palette Wizard"));
        });
    }

    #[test]
    fn palette_wizard_interprets_keys() {
        assert_eq!(
            interpret_palette_wizard_input("1\n"),
            PaletteWizardAction::AddPreset("#FF0000")
        );
        assert_eq!(
            interpret_palette_wizard_input("x\n"),
            PaletteWizardAction::AddPreset("X")
        );
        assert_eq!(
            interpret_palette_wizard_input("r\n"),
            PaletteWizardAction::AddRgb
        );
        assert_eq!(
            interpret_palette_wizard_input("s\n"),
            PaletteWizardAction::Save
        );
    }

    #[test]
    fn colorpack_wizard_interprets_palette_selection_keys() {
        assert_eq!(
            interpret_palette_selection_input("1\n"),
            PaletteSelectionAction::Select('1')
        );
        assert_eq!(
            interpret_palette_selection_input("0\n"),
            PaletteSelectionAction::Skip
        );
        assert_eq!(
            interpret_palette_selection_input("q\n"),
            PaletteSelectionAction::Cancel
        );
        assert_eq!(
            interpret_palette_selection_input("zz\n"),
            PaletteSelectionAction::Invalid
        );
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
            assert_eq!(list_output, vec!["default", "sunset"]);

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
            assert_eq!(list_output, vec!["default"]);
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
            assert_eq!(list_output, vec!["combo", "default"]);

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
            assert_eq!(list_output, vec!["default"]);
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
                    "greet",
                    "--text",
                    "Hello",
                    "--colorpack",
                    "warmpack",
                ],
                cwd,
            )
            .expect("save text object");
            assert_eq!(save_output, vec!["saved text object greet"]);

            let list_output = run_args(&["pal", "text", "list"], cwd).expect("list text objects");
            assert_eq!(list_output, vec!["greet", "hello"]);

            let get_output =
                run_args(&["pal", "text", "get", "greet"], cwd).expect("get text object");
            let text_object: TextObject =
                serde_json::from_str(&get_output[0]).expect("parse textobject json");
            assert_eq!(text_object.name, "greet");
            assert_eq!(text_object.text, "Hello");
            assert_eq!(text_object.color_packs[0].id, "warmpack");

            let play_output = run_args(&["pal", "play", "greet"], cwd).expect("play text object");
            assert_eq!(play_output, vec!["\u{1b}[38;2;17;34;51mHello\u{1b}[0m"]);

            let delete_output =
                run_args(&["pal", "text", "delete", "greet"], cwd).expect("delete text object");
            assert_eq!(delete_output, vec!["deleted text object greet"]);

            let list_output =
                run_args(&["pal", "text", "list"], cwd).expect("list text objects after delete");
            assert_eq!(list_output, vec!["hello"]);
        });
    }

    #[test]
    fn text_save_action_shift_left_persists_custom_action() {
        with_test_env("text-save-action-shift-left", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "shifted",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-left",
                ],
                cwd,
            )
            .expect("text save with action");

            let get_output = run_args(&["pal", "text", "get", "shifted"], cwd).expect("text get");
            let text_object: TextObject =
                serde_json::from_str(&get_output[0]).expect("parse text object");
            assert_eq!(text_object.actions.len(), 1);
            assert_eq!(
                text_object.actions[0].kind,
                ActionKind::Custom("shift_left".to_string())
            );
        });
    }

    #[test]
    fn text_save_repeated_actions_with_intervals_persist_in_order() {
        with_test_env("text-save-repeated-actions", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "multi",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-right:3",
                    "--action",
                    "shift-left",
                ],
                cwd,
            )
            .expect("text save with repeated actions");

            let get_output = run_args(&["pal", "text", "get", "multi"], cwd).expect("text get");
            let text_object: TextObject =
                serde_json::from_str(&get_output[0]).expect("parse text object");
            assert_eq!(text_object.actions.len(), 2);
            assert_eq!(
                text_object.actions[0].kind,
                ActionKind::Custom("shift_right".to_string())
            );
            assert_eq!(
                text_object.actions[0]
                    .params
                    .get("frame_interval")
                    .expect("interval present"),
                "3"
            );
            assert_eq!(
                text_object.actions[1].kind,
                ActionKind::Custom("shift_left".to_string())
            );
            assert!(
                text_object.actions[1]
                    .params
                    .get("frame_interval")
                    .is_none()
            );
        });
    }

    #[test]
    fn text_save_action_with_interval_start_duration_persists_params() {
        with_test_env("text-save-action-windowed", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "windowed",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-left:2:3:4",
                ],
                cwd,
            )
            .expect("text save with windowed action");

            let get_output = run_args(&["pal", "text", "get", "windowed"], cwd).expect("text get");
            let text_object: TextObject =
                serde_json::from_str(&get_output[0]).expect("parse text object");
            assert_eq!(text_object.actions.len(), 1);
            assert_eq!(
                text_object.actions[0]
                    .params
                    .get("frame_interval")
                    .expect("interval present"),
                "2"
            );
            assert_eq!(
                text_object.actions[0]
                    .params
                    .get("frame_start")
                    .expect("start present"),
                "3"
            );
            assert_eq!(
                text_object.actions[0]
                    .params
                    .get("frame_duration")
                    .expect("duration present"),
                "4"
            );
        });
    }

    #[test]
    fn text_save_with_grid_and_cell_persists_uniform_grid_target() {
        with_test_env("text-save-grid-cell", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "grided",
                    "--text",
                    "Hi",
                    "--colorpack",
                    "warmpack",
                    "--grid",
                    "2x2",
                    "--cell",
                    "0,1",
                ],
                cwd,
            )
            .expect("text save with grid");

            let get_output = run_args(&["pal", "text", "get", "grided"], cwd).expect("text get");
            let text_object: TextObject =
                serde_json::from_str(&get_output[0]).expect("parse text object");
            assert_eq!(
                text_object.uniform_grid_target,
                Some(UniformGridTarget {
                    rows: 2,
                    cols: 2,
                    cell_row: 0,
                    cell_col: 1
                })
            );
        });
    }

    #[test]
    fn text_save_rejects_invalid_grid_cell() {
        with_test_env("text-save-grid-cell-invalid", |cwd| {
            run_args(&["pal", "palette", "save", "warm", "--fg", "#112233"], cwd)
                .expect("save warm palette");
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

            let error = run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "grided",
                    "--text",
                    "Hi",
                    "--colorpack",
                    "warmpack",
                    "--grid",
                    "2x2",
                    "--cell",
                    "2,0",
                ],
                cwd,
            )
            .expect_err("invalid cell should fail");

            assert!(format!("{error:#}").contains("invalid cell"));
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
    fn play_with_debug_plan_flag_keeps_normal_play_unchanged_when_absent() {
        with_test_env("play-debug-plan-normal-unchanged", |cwd| {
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
    fn play_debug_plan_includes_runtime_metadata_and_deferred_notes() {
        with_test_env("play-debug-plan-metadata", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("planned-obj", "hello", "warmpack");
            text_object.run_spec = Some(RunSpec {
                animation_style: None,
                duration_ms: None,
                duration_mode: pal_core::DurationMode::Fixed,
                interrupt_policy: InterruptPolicy::None,
                render_target: RenderTarget {
                    anchor: Anchor::Prompt,
                    offset: 3,
                    width_mode: WidthMode::Columns(12),
                    height_mode: HeightMode::Lines(2),
                    clip_policy: ClipPolicy::Clip,
                    clear_policy: ClearPolicy::ClearRect,
                    restore_policy: pal_core::RestorePolicy::BackToPrompt,
                    restore_mode: RestoreMode::RestoreLastPalDrawn,
                },
                clear_policy: ClearPolicy::ClearRect,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
                next: None,
                wait_key: None,
                prompt_placement: PromptPlacement::NewLine,
            });
            persist_text_object(cwd, text_object);

            let output = run_args(&["pal", "play", "planned-obj", "--debug-plan"], cwd)
                .expect("debug plan play succeeds");
            let debug_json: serde_json::Value =
                serde_json::from_str(&output[0]).expect("parse debug json");

            assert_eq!(debug_json["output_preview"], "hello");
            assert_eq!(debug_json["execute_target"], false);
            assert_eq!(debug_json["frames"][0]["target"]["anchor"], "prompt");
            assert_eq!(debug_json["frames"][0]["target"]["offset"], 3);
            assert_eq!(
                debug_json["frames"][0]["target"]["width_mode"],
                "columns(12)"
            );
            assert_eq!(debug_json["frames"][0]["target"]["height_mode"], "lines(2)");
            assert_eq!(
                debug_json["frames"][0]["cursor_execution"],
                "deferred(render-target placement is deferred until target execution is enabled)"
            );
            assert_eq!(debug_json["frames"][0]["clear_plan"], "clear_rect");
            assert_eq!(
                debug_json["frames"][0]["clear_execution"],
                "deferred(ClearRect)"
            );
            assert_eq!(
                debug_json["frames"][0]["restore_plan"]["policy"],
                "BackToPrompt"
            );
            assert_eq!(
                debug_json["frames"][0]["restore_plan"]["mode"],
                "RestoreLastPalDrawn"
            );
            assert_eq!(
                debug_json["frames"][0]["restore_execution"],
                "deferred(BackToPrompt/RestoreLastPalDrawn)"
            );
            assert!(
                debug_json["frames"][0]["deferred_execution_notes"]
                    .as_array()
                    .expect("deferred notes array")
                    .iter()
                    .any(|note| note
                        .as_str()
                        .expect("note string")
                        .contains("render-target placement is deferred"))
            );
            assert!(!output[0].contains('\u{1b}'));
            assert!(!output[0].contains("[H"));
            assert!(!output[0].contains("[J"));
        });
    }

    #[test]
    fn play_animate_emits_multiple_frames_and_respects_frame_count() {
        with_test_env("play-animate-frame-count", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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
                &[
                    "pal",
                    "play",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--animate",
                    "--frames",
                    "3",
                ],
                cwd,
            )
            .expect("animate play succeeds");

            assert_eq!(output, vec!["hello\nhello\nhello"]);
        });
    }

    #[test]
    fn play_animate_debug_plan_reports_capped_fps() {
        with_test_env("play-animate-debug-plan-fps", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    max_fps: 12,
                    force_tier: Some(CapabilityTierName::Plain),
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
                &[
                    "pal",
                    "play",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--animate",
                    "--frames",
                    "2",
                    "--fps",
                    "60",
                    "--debug-plan",
                ],
                cwd,
            )
            .expect("animate debug plan succeeds");
            let debug_json: serde_json::Value =
                serde_json::from_str(&output[0]).expect("parse debug json");

            assert_eq!(debug_json["animate"], true);
            assert_eq!(debug_json["requested_fps"], 60);
            assert_eq!(debug_json["frame_count"], 2);
            assert_eq!(debug_json["effective_fps"], 12);
            assert_eq!(debug_json["max_fps"], 12);
            assert_eq!(debug_json["fps_cap_source"], "settings.max_fps");
            assert_eq!(debug_json["preview_requested"], false);
            assert_eq!(debug_json["preview_controls_enabled"], false);
            assert_eq!(debug_json["supported_keys"], serde_json::Value::Null);
            assert_eq!(debug_json["randomizer_enabled"], false);
            assert_eq!(debug_json["randomize_on_start"], false);
            assert_eq!(debug_json["randomizer_profile"], serde_json::Value::Null);
            assert_eq!(
                debug_json["supported_randomized_fields"],
                serde_json::Value::Null
            );
            assert_eq!(debug_json["loop_requested"], false);
            assert_eq!(debug_json["loop_effective"], false);
            assert_eq!(debug_json["stop_condition"], "frame_count");
            assert_eq!(debug_json["raw_mode_required"], false);
            assert_eq!(debug_json["stop_on_key_enabled"], false);
            assert_eq!(debug_json["frame_separator"], "\n");
            assert_eq!(debug_json["clear_each_frame_requested"], false);
            assert_eq!(debug_json["clear_each_frame_effective"], false);
            assert_eq!(debug_json["clear_executes_per_frame"], false);
            assert_eq!(debug_json["reposition_executes_per_frame"], false);
        });
    }

    #[test]
    fn play_preview_requires_animate_in_cli_parser() {
        let parse_error = Cli::try_parse_from(["pal", "play", "hello", "--preview"])
            .expect_err("preview without animate should fail clap validation");

        assert!(parse_error.to_string().contains("--animate"));
    }

    #[test]
    fn play_preview_controls_requires_preview_in_cli_parser() {
        let parse_error = Cli::try_parse_from(["pal", "play", "hello", "--preview-controls"])
            .expect_err("preview controls without preview should fail clap validation");

        assert!(parse_error.to_string().contains("--preview"));
    }

    #[test]
    fn play_loop_requires_preview_in_cli_parser() {
        let parse_error = Cli::try_parse_from(["pal", "play", "hello", "--animate", "--loop"])
            .expect_err("loop without preview should fail clap validation");

        assert!(parse_error.to_string().contains("--preview"));
    }

    #[test]
    fn play_animate_debug_plan_reports_preview_flags() {
        with_test_env("play-animate-preview-debug-plan", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    max_fps: 20,
                    force_tier: Some(CapabilityTierName::Plain),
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
                &[
                    "pal",
                    "play",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--animate",
                    "--preview",
                    "--frames",
                    "2",
                    "--fps",
                    "12",
                    "--debug-plan",
                ],
                cwd,
            )
            .expect("animate preview debug plan succeeds");
            let debug_json: serde_json::Value =
                serde_json::from_str(&output[0]).expect("parse debug json");

            assert_eq!(debug_json["preview_requested"], true);
            assert_eq!(debug_json["preview_controls_enabled"], false);
            assert_eq!(debug_json["supported_keys"], serde_json::Value::Null);
            assert_eq!(debug_json["randomizer_enabled"], false);
            assert_eq!(debug_json["loop_requested"], false);
            assert_eq!(debug_json["loop_effective"], false);
            assert_eq!(debug_json["stop_condition"], "frame_count_or_key_press");
            assert_eq!(debug_json["raw_mode_required"], true);
            assert_eq!(debug_json["stop_on_key_enabled"], true);
            assert_eq!(debug_json["frame_count"], 2);
            assert_eq!(debug_json["requested_fps"], 12);
            assert_eq!(debug_json["effective_fps"], 12);
        });
    }

    #[test]
    fn play_animate_debug_plan_reports_loop_flags() {
        with_test_env("play-animate-preview-loop-debug-plan", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    max_fps: 20,
                    force_tier: Some(CapabilityTierName::Plain),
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
                &[
                    "pal",
                    "play",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--animate",
                    "--preview",
                    "--loop",
                    "--frames",
                    "2",
                    "--fps",
                    "12",
                    "--debug-plan",
                ],
                cwd,
            )
            .expect("animate preview loop debug plan succeeds");
            let debug_json: serde_json::Value =
                serde_json::from_str(&output[0]).expect("parse debug json");

            assert_eq!(debug_json["preview_requested"], true);
            assert_eq!(debug_json["preview_controls_enabled"], false);
            assert_eq!(debug_json["supported_keys"], serde_json::Value::Null);
            assert_eq!(debug_json["randomizer_enabled"], false);
            assert_eq!(debug_json["loop_requested"], true);
            assert_eq!(debug_json["loop_effective"], true);
            assert_eq!(debug_json["stop_condition"], "key_press");
            assert_eq!(debug_json["raw_mode_required"], true);
            assert_eq!(debug_json["stop_on_key_enabled"], true);
        });
    }

    #[test]
    fn play_animate_debug_plan_reports_preview_controls_flags() {
        with_test_env("play-animate-preview-controls-debug-plan", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    max_fps: 20,
                    force_tier: Some(CapabilityTierName::Plain),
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
                &[
                    "pal",
                    "play",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--animate",
                    "--preview",
                    "--preview-controls",
                    "--loop",
                    "--frames",
                    "2",
                    "--fps",
                    "12",
                    "--debug-plan",
                ],
                cwd,
            )
            .expect("animate preview controls debug plan succeeds");
            let debug_json: serde_json::Value =
                serde_json::from_str(&output[0]).expect("parse debug json");

            assert_eq!(debug_json["preview_requested"], true);
            assert_eq!(debug_json["preview_controls_enabled"], true);
            assert_eq!(
                debug_json["supported_keys"],
                serde_json::json!(["q", "Esc", "Ctrl+C", "Space", "r"])
            );
            assert_eq!(debug_json["randomizer_enabled"], true);
            assert_eq!(debug_json["randomize_on_start"], false);
            assert_eq!(debug_json["randomizer_profile"], serde_json::Value::Null);
            assert_eq!(
                debug_json["supported_randomized_fields"],
                serde_json::json!([
                    "color_phase_offset",
                    "motion_actions",
                    "interval",
                    "start",
                    "duration"
                ])
            );
            assert_eq!(debug_json["loop_requested"], true);
            assert_eq!(debug_json["loop_effective"], true);
            assert_eq!(debug_json["stop_condition"], "quit_key_or_ctrl_c");
        });
    }

    #[test]
    fn play_randomize_on_start_requires_preview_controls_in_cli_parser() {
        let parse_error =
            Cli::try_parse_from(["pal", "play", "hello", "--animate", "--randomize-on-start"])
                .expect_err(
                    "randomize-on-start without preview-controls should fail clap validation",
                );

        assert!(parse_error.to_string().contains("--preview-controls"));
    }

    #[test]
    fn play_animate_debug_plan_reports_randomize_on_start() {
        with_test_env("play-animate-randomize-on-start-debug-plan", |cwd| {
            let output = run_args(
                &[
                    "pal",
                    "play",
                    "hello",
                    "--animate",
                    "--preview",
                    "--preview-controls",
                    "--randomize-on-start",
                    "--frames",
                    "2",
                    "--debug-plan",
                ],
                cwd,
            )
            .expect("animate randomize-on-start debug plan succeeds");
            let debug_json: serde_json::Value =
                serde_json::from_str(&output[0]).expect("parse debug json");
            assert_eq!(debug_json["randomizer_enabled"], true);
            assert_eq!(debug_json["randomize_on_start"], true);
            assert_eq!(debug_json["randomizer_profile"], serde_json::Value::Null);
        });
    }

    #[test]
    fn randomizer_profile_crud_roundtrips_in_catalog() {
        with_test_env("randomizer-profile-crud", |cwd| {
            let list_output =
                run_args(&["pal", "randomizer", "list"], cwd).expect("list randomizer profiles");
            assert!(list_output.iter().any(|name| name == "matrix"));

            run_args(
                &[
                    "pal",
                    "randomizer",
                    "save",
                    "bouncey",
                    "--action",
                    "bounce-horizontal",
                    "--interval-range",
                    "2..2",
                    "--start-range",
                    "1..1",
                    "--duration-range",
                    "3..3",
                    "--duration-optional",
                    "false",
                    "--action-count-range",
                    "1..1",
                    "--phase-offset-range",
                    "7..7",
                ],
                cwd,
            )
            .expect("save randomizer profile");

            let list_output = run_args(&["pal", "randomizer", "list"], cwd)
                .expect("list randomizer profiles after save");
            assert!(list_output.iter().any(|name| name == "bouncey"));

            let get_output = run_args(&["pal", "randomizer", "get", "bouncey"], cwd)
                .expect("get randomizer profile");
            let profile_json: serde_json::Value =
                serde_json::from_str(&get_output[0]).expect("parse profile json");
            assert_eq!(profile_json["name"], "bouncey");
            assert_eq!(profile_json["phase_offset_range"]["min"], 7);

            run_args(&["pal", "randomizer", "delete", "bouncey"], cwd)
                .expect("delete randomizer profile");
            let list_output = run_args(&["pal", "randomizer", "list"], cwd)
                .expect("list randomizer profiles after delete");
            assert!(!list_output.iter().any(|name| name == "bouncey"));
        });
    }

    #[test]
    fn play_randomizer_missing_profile_errors_clearly() {
        with_test_env("play-missing-randomizer-profile", |cwd| {
            let err = run_args(
                &[
                    "pal",
                    "play",
                    "hello",
                    "--animate",
                    "--preview",
                    "--preview-controls",
                    "--randomizer",
                    "nope",
                    "--debug-plan",
                ],
                cwd,
            )
            .expect_err("missing profile should error");
            assert!(
                err.to_string()
                    .contains("randomizer profile `nope` not found")
            );
        });
    }

    #[test]
    fn selected_randomizer_profile_bounds_randomized_state() {
        let config = plan_animation_config(
            5,
            Some(30),
            30,
            false,
            "\n",
            false,
            true,
            false,
            true,
            true,
            false,
        );
        let profile = RandomizerProfile {
            name: "tight".to_string(),
            action_pool: vec![RandomizerActionKind::ShiftLeft],
            interval_range: U16Range { min: 2, max: 2 },
            start_range: U16Range { min: 3, max: 3 },
            duration_range: U16Range { min: 5, max: 5 },
            duration_optional: false,
            action_count_range: U16Range { min: 1, max: 1 },
            phase_offset_range: U16Range { min: 7, max: 7 },
        };
        let mut randomizer = PreviewRandomizer::new(123);
        let state = randomizer.next_state(&config, Some(&profile));
        assert_eq!(state.phase_offset, 7);
        let actions = state
            .motion_actions
            .as_ref()
            .expect("profile-based state should override actions");
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].interval, 2);
        assert_eq!(actions[0].start, 3);
        assert_eq!(actions[0].duration, Some(5));
    }

    #[test]
    fn preview_randomizer_is_deterministic_and_bounded() {
        let config = plan_animation_config(
            5,
            Some(30),
            30,
            false,
            "\n",
            false,
            true,
            false,
            true,
            true,
            false,
        );
        let mut randomizer = PreviewRandomizer::new(12345);
        let first = randomizer.next_state(&config, None);
        let mut randomizer_again = PreviewRandomizer::new(12345);
        let second = randomizer_again.next_state(&config, None);

        assert_eq!(first.phase_offset, second.phase_offset);
        assert_eq!(first.motion_actions, second.motion_actions);
        assert!(first.phase_offset >= 1);
        assert!(first.phase_offset <= usize::from(config.frame_count) * 4);
        let actions = first
            .motion_actions
            .as_ref()
            .expect("randomized state should include action overrides");
        assert!(!actions.is_empty());
        for action in actions {
            assert!((1..=4).contains(&action.interval));
            assert!(action.start <= 8);
            if let Some(duration) = action.duration {
                assert!((1..=12).contains(&duration));
            }
        }
    }

    #[test]
    fn play_animate_uses_custom_frame_separator() {
        with_test_env("play-animate-custom-separator", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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
                &[
                    "pal",
                    "play",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--animate",
                    "--frames",
                    "3",
                    "--frame-separator",
                    "<frame>",
                ],
                cwd,
            )
            .expect("animate play succeeds");

            assert_eq!(output, vec!["hello<frame>hello<frame>hello"]);
        });
    }

    #[test]
    fn play_animate_hide_cursor_wraps_output() {
        with_test_env("play-animate-hide-cursor", |cwd| {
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
                &[
                    "pal",
                    "play",
                    "--text",
                    "ab",
                    "--colorpack",
                    "warmpack",
                    "--animate",
                    "--frames",
                    "2",
                    "--hide-cursor",
                ],
                cwd,
            )
            .expect("animate hide cursor");

            assert!(output[0].starts_with("\u{1b}[?25l"));
            assert!(output[0].ends_with("\u{1b}[?25h"));
        });
    }

    #[test]
    fn play_animate_debug_plan_preview_implies_hide_cursor() {
        with_test_env("play-animate-preview-hide-cursor-debug", |cwd| {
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
                &[
                    "pal",
                    "play",
                    "--text",
                    "ab",
                    "--colorpack",
                    "warmpack",
                    "--animate",
                    "--preview",
                    "--debug-plan",
                ],
                cwd,
            )
            .expect("animate preview debug plan");
            let debug_json: serde_json::Value = serde_json::from_str(&output[0]).expect("json");
            assert_eq!(debug_json["hide_cursor"], true);
        });
    }

    #[test]
    fn play_animate_advances_color_phase_across_frames() {
        with_test_env("play-animate-phase", |cwd| {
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
                    "pal", "palette", "save", "pulse", "--fg", "#010203", "#040506",
                ],
                cwd,
            )
            .expect("save palette");
            run_args(
                &[
                    "pal",
                    "colorpack",
                    "save",
                    "pulsepack",
                    "--fg-palette",
                    "pulse",
                ],
                cwd,
            )
            .expect("save colorpack");

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "--text",
                    "ab",
                    "--colorpack",
                    "pulsepack",
                    "--animate",
                    "--frames",
                    "2",
                ],
                cwd,
            )
            .expect("animate play succeeds");

            assert_eq!(
                output,
                vec![concat!(
                    "\u{1b}[38;2;1;2;3ma\u{1b}[38;2;4;5;6mb\u{1b}[0m",
                    "\n",
                    "\u{1b}[38;2;4;5;6ma\u{1b}[38;2;1;2;3mb\u{1b}[0m"
                )]
            );
        });
    }

    #[test]
    fn play_textobject_one_shot_unchanged_when_shift_action_present() {
        with_test_env("play-shift-one-shot-unchanged", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("shift-one-shot", "abcd", "warmpack");
            text_object.actions.push(Action {
                id: "a1".to_string(),
                kind: ActionKind::Custom("shift_left".to_string()),
                start_at_ms: None,
                duration_ms: None,
                easing: None,
                params: BTreeMap::new(),
                requires_representation: RepresentationRequirement::SegmentGrid,
            });
            persist_text_object(cwd, text_object);

            let output = run_args(&["pal", "play", "shift-one-shot"], cwd).expect("play one-shot");
            assert_eq!(output, vec!["abcd"]);
        });
    }

    #[test]
    fn play_animate_shift_left_changes_text_per_frame() {
        with_test_env("play-animate-shift-left", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("shift-left-obj", "abcd", "warmpack");
            text_object.actions.push(Action {
                id: "a1".to_string(),
                kind: ActionKind::Custom("shift_left".to_string()),
                start_at_ms: None,
                duration_ms: None,
                easing: None,
                params: BTreeMap::new(),
                requires_representation: RepresentationRequirement::SegmentGrid,
            });
            persist_text_object(cwd, text_object);

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "shift-left-obj",
                    "--animate",
                    "--frames",
                    "3",
                ],
                cwd,
            )
            .expect("animate shift-left");
            assert_eq!(output, vec!["abcd\nbcd \ncd  "]);
        });
    }

    #[test]
    fn play_animate_shift_right_changes_text_per_frame() {
        with_test_env("play-animate-shift-right", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("shift-right-obj", "abcd", "warmpack");
            text_object.actions.push(Action {
                id: "a1".to_string(),
                kind: ActionKind::Custom("shift_right".to_string()),
                start_at_ms: None,
                duration_ms: None,
                easing: None,
                params: BTreeMap::new(),
                requires_representation: RepresentationRequirement::SegmentGrid,
            });
            persist_text_object(cwd, text_object);

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "shift-right-obj",
                    "--animate",
                    "--frames",
                    "3",
                ],
                cwd,
            )
            .expect("animate shift-right");
            assert_eq!(output, vec!["abcd\n abc\n  ab"]);
        });
    }

    #[test]
    fn play_animate_shift_up_changes_lines_per_frame() {
        with_test_env("play-animate-shift-up", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("shift-up-obj", "aa\nbb\ncc", "warmpack");
            text_object.actions.push(Action {
                id: "a1".to_string(),
                kind: ActionKind::Custom("shift_up".to_string()),
                start_at_ms: None,
                duration_ms: None,
                easing: None,
                params: BTreeMap::new(),
                requires_representation: RepresentationRequirement::SegmentGrid,
            });
            persist_text_object(cwd, text_object);

            let output = run_args(
                &["pal", "play", "shift-up-obj", "--animate", "--frames", "3"],
                cwd,
            )
            .expect("animate shift-up");
            assert_eq!(output, vec!["aa\nbb\ncc\nbb\ncc\n\ncc\n\n"]);
        });
    }

    #[test]
    fn play_animate_shift_down_changes_lines_per_frame() {
        with_test_env("play-animate-shift-down", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("shift-down-obj", "aa\nbb\ncc", "warmpack");
            text_object.actions.push(Action {
                id: "a1".to_string(),
                kind: ActionKind::Custom("shift_down".to_string()),
                start_at_ms: None,
                duration_ms: None,
                easing: None,
                params: BTreeMap::new(),
                requires_representation: RepresentationRequirement::SegmentGrid,
            });
            persist_text_object(cwd, text_object);

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "shift-down-obj",
                    "--animate",
                    "--frames",
                    "3",
                ],
                cwd,
            )
            .expect("animate shift-down");
            assert_eq!(output, vec!["aa\nbb\ncc\n\naa\nbb\n\n\naa"]);
        });
    }

    #[test]
    fn play_animate_shift_interval_controls_when_action_triggers() {
        with_test_env("play-animate-shift-interval", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "shift-interval",
                    "--text",
                    "abcd",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-left:2",
                ],
                cwd,
            )
            .expect("save action with interval");

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "shift-interval",
                    "--animate",
                    "--frames",
                    "4",
                ],
                cwd,
            )
            .expect("animate shift interval");
            assert_eq!(output, vec!["abcd\nabcd\nbcd \nbcd "]);
        });
    }

    #[test]
    fn play_animate_multiple_actions_apply_in_persisted_order() {
        with_test_env("play-animate-shift-order", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "shift-order",
                    "--text",
                    "abcd",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-left",
                    "--action",
                    "shift-right",
                ],
                cwd,
            )
            .expect("save ordered actions");

            let output = run_args(
                &["pal", "play", "shift-order", "--animate", "--frames", "2"],
                cwd,
            )
            .expect("animate ordered actions");
            assert_eq!(output, vec!["abcd\n bcd"]);
        });
    }

    #[test]
    fn play_animate_shift_up_interval_controls_when_action_triggers() {
        with_test_env("play-animate-shift-up-interval", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "shift-up-interval",
                    "--text",
                    "aa\nbb\ncc",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-up:2",
                ],
                cwd,
            )
            .expect("save vertical interval action");

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "shift-up-interval",
                    "--animate",
                    "--frames",
                    "4",
                ],
                cwd,
            )
            .expect("animate vertical shift interval");
            assert_eq!(output, vec!["aa\nbb\ncc\naa\nbb\ncc\nbb\ncc\n\nbb\ncc\n"]);
        });
    }

    #[test]
    fn play_animate_shift_start_delays_action() {
        with_test_env("play-animate-shift-start-delay", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "shift-start-delay",
                    "--text",
                    "abcd",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-left:1:2",
                ],
                cwd,
            )
            .expect("save delayed action");

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "shift-start-delay",
                    "--animate",
                    "--frames",
                    "4",
                ],
                cwd,
            )
            .expect("animate delayed action");
            assert_eq!(output, vec!["abcd\nabcd\nbcd \ncd  "]);
        });
    }

    #[test]
    fn play_animate_shift_duration_stops_action() {
        with_test_env("play-animate-shift-duration-stop", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "shift-duration-stop",
                    "--text",
                    "abcd",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-left:1:1:2",
                ],
                cwd,
            )
            .expect("save duration-limited action");

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "shift-duration-stop",
                    "--animate",
                    "--frames",
                    "5",
                ],
                cwd,
            )
            .expect("animate duration-limited action");
            assert_eq!(output, vec!["abcd\nbcd \ncd  \ncd  \ncd  "]);
        });
    }

    #[test]
    fn play_animate_interval_is_relative_to_start() {
        with_test_env("play-animate-shift-interval-relative-start", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "shift-relative-start",
                    "--text",
                    "abcd",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-left:2:1",
                ],
                cwd,
            )
            .expect("save interval relative action");

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "shift-relative-start",
                    "--animate",
                    "--frames",
                    "6",
                ],
                cwd,
            )
            .expect("animate interval relative action");
            assert_eq!(output, vec!["abcd\nbcd \nbcd \ncd  \ncd  \nd   "]);
        });
    }

    #[test]
    fn play_animate_combined_actions_with_different_windows_work() {
        with_test_env("play-animate-shift-windowed-combined", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "shift-windowed-combined",
                    "--text",
                    "ab\ncd\nef",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-left:1:1:2",
                    "--action",
                    "shift-up:2:2",
                ],
                cwd,
            )
            .expect("save combined windowed actions");

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "shift-windowed-combined",
                    "--animate",
                    "--frames",
                    "5",
                ],
                cwd,
            )
            .expect("animate combined windowed actions");
            assert_eq!(
                output,
                vec!["ab\ncd\nef\nb \nd \nf \n  \n  \n\n  \n  \n\n  \n\n"]
            );
        });
    }

    #[test]
    fn play_animate_combined_horizontal_and_vertical_actions() {
        with_test_env("play-animate-shift-combined", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "shift-combined",
                    "--text",
                    "ab\ncd\nef",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "shift-left",
                    "--action",
                    "shift-up",
                ],
                cwd,
            )
            .expect("save combined actions");

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "shift-combined",
                    "--animate",
                    "--frames",
                    "2",
                ],
                cwd,
            )
            .expect("animate combined actions");
            assert_eq!(output, vec!["ab\ncd\nef\nd \nf \n"]);
        });
    }

    #[test]
    fn play_animate_shift_keeps_color_phase_progression() {
        with_test_env("play-animate-shift-color-phase", |cwd| {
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
                    "pal", "palette", "save", "pulse", "--fg", "#010203", "#040506",
                ],
                cwd,
            )
            .expect("save palette");
            run_args(
                &[
                    "pal",
                    "colorpack",
                    "save",
                    "pulsepack",
                    "--fg-palette",
                    "pulse",
                ],
                cwd,
            )
            .expect("save colorpack");

            let mut text_object = minimal_text_object("shift-phase", "ab", "pulsepack");
            text_object.actions.push(Action {
                id: "a1".to_string(),
                kind: ActionKind::Custom("shift_left".to_string()),
                start_at_ms: None,
                duration_ms: None,
                easing: None,
                params: BTreeMap::new(),
                requires_representation: RepresentationRequirement::SegmentGrid,
            });
            persist_text_object(cwd, text_object);

            let output = run_args(
                &["pal", "play", "shift-phase", "--animate", "--frames", "2"],
                cwd,
            )
            .expect("animate shift with phase");

            assert!(output[0].contains("\u{1b}[38;2;1;2;3ma"));
            assert!(output[0].contains("\u{1b}[38;2;4;5;6mb"));
            assert!(output[0].contains("\n"));
            assert!(output[0].contains("\u{1b}[38;2;4;5;6mb"));
        });
    }

    #[test]
    fn play_animate_blink_alternates_visible_and_blank() {
        with_test_env("play-animate-blink", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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
            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "blink-obj",
                    "--text",
                    "ab",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "blink",
                ],
                cwd,
            )
            .expect("save blink");
            let output = run_args(
                &["pal", "play", "blink-obj", "--animate", "--frames", "3"],
                cwd,
            )
            .expect("animate blink");
            assert_eq!(output, vec!["ab\n\nab"]);
        });
    }

    #[test]
    fn play_animate_bounce_horizontal_changes_direction() {
        with_test_env("play-animate-bounce-horizontal", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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
            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "bounce-h",
                    "--text",
                    "ab",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "bounce-horizontal",
                ],
                cwd,
            )
            .expect("save bounce");
            let output = run_args(
                &["pal", "play", "bounce-h", "--animate", "--frames", "14"],
                cwd,
            )
            .expect("animate bounce");
            let frames = output[0].split('\n').collect::<Vec<_>>();
            assert_ne!(frames[2], frames[8]);
        });
    }

    #[test]
    fn play_animate_wave_horizontal_offsets_lines_differently() {
        with_test_env("play-animate-wave-horizontal", |cwd| {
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
            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "wave-h",
                    "--text",
                    "a\nb",
                    "--colorpack",
                    "warmpack",
                    "--action",
                    "wave-horizontal",
                ],
                cwd,
            )
            .expect("save wave");
            let output = run_args(
                &["pal", "play", "wave-h", "--animate", "--frames", "2"],
                cwd,
            )
            .expect("animate wave");
            assert!(output[0].contains(" a\n  b"));
        });
    }

    #[test]
    fn play_textobject_with_grid_renders_into_selected_cell() {
        with_test_env("play-grid-cell-one-shot", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "grid-play",
                    "--text",
                    "Hi",
                    "--colorpack",
                    "warmpack",
                    "--grid",
                    "2x2",
                    "--cell",
                    "0,1",
                ],
                cwd,
            )
            .expect("save text with grid");

            let output = run_args(&["pal", "play", "grid-play"], cwd).expect("play one-shot");
            assert_eq!(output, vec!["  Hi"]);
        });
    }

    #[test]
    fn play_animate_with_grid_applies_motion_inside_cell_content() {
        with_test_env("play-grid-cell-animate-motion", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            run_args(
                &[
                    "pal",
                    "text",
                    "save",
                    "grid-anim",
                    "--text",
                    "ab",
                    "--colorpack",
                    "warmpack",
                    "--grid",
                    "2x2",
                    "--cell",
                    "0,1",
                    "--action",
                    "shift-left",
                ],
                cwd,
            )
            .expect("save text with grid and action");

            let output = run_args(
                &["pal", "play", "grid-anim", "--animate", "--frames", "2"],
                cwd,
            )
            .expect("play animate grid");
            assert_eq!(output, vec!["  ab\n  b "]);
        });
    }

    #[test]
    fn play_animate_ignores_unsupported_actions() {
        with_test_env("play-animate-unsupported-action-ignored", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("unsupported-action", "abcd", "warmpack");
            text_object.actions.push(Action {
                id: "a1".to_string(),
                kind: ActionKind::Move,
                start_at_ms: None,
                duration_ms: None,
                easing: None,
                params: BTreeMap::new(),
                requires_representation: RepresentationRequirement::CharGrid,
            });
            persist_text_object(cwd, text_object);

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "unsupported-action",
                    "--animate",
                    "--frames",
                    "2",
                ],
                cwd,
            )
            .expect("animate with unsupported action");
            assert_eq!(output, vec!["abcd\nabcd"]);
        });
    }

    #[test]
    fn play_execute_target_emits_top_anchor_cursor_ansi() {
        with_test_env("play-execute-target-top-anchor", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("top-obj", "hello", "warmpack");
            text_object.run_spec = Some(RunSpec {
                animation_style: None,
                duration_ms: None,
                duration_mode: pal_core::DurationMode::Fixed,
                interrupt_policy: InterruptPolicy::None,
                render_target: RenderTarget {
                    anchor: Anchor::Top,
                    offset: 2,
                    width_mode: WidthMode::Full,
                    height_mode: HeightMode::Auto,
                    clip_policy: ClipPolicy::Clip,
                    clear_policy: ClearPolicy::None,
                    restore_policy: pal_core::RestorePolicy::LeaveCursorAtBottom,
                    restore_mode: RestoreMode::RestoreLastPalDrawn,
                },
                clear_policy: ClearPolicy::None,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
                next: None,
                wait_key: None,
                prompt_placement: PromptPlacement::NewLine,
            });
            persist_text_object(cwd, text_object);

            let execute_output = run_args(&["pal", "play", "top-obj", "--execute-target"], cwd)
                .expect("execute-target play");

            assert_eq!(execute_output, vec!["\u{1b}[3;1Hhello"]);
        });
    }

    #[test]
    fn play_animate_reuses_execute_target_prefixes_per_frame() {
        with_test_env("play-animate-execute-target", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("anim-screen", "hello", "warmpack");
            text_object.run_spec = Some(RunSpec {
                animation_style: Some("phase".to_string()),
                duration_ms: None,
                duration_mode: pal_core::DurationMode::Fixed,
                interrupt_policy: InterruptPolicy::None,
                render_target: RenderTarget {
                    anchor: Anchor::Cursor,
                    offset: 0,
                    width_mode: WidthMode::Full,
                    height_mode: HeightMode::Auto,
                    clip_policy: ClipPolicy::Clip,
                    clear_policy: ClearPolicy::ClearScreen,
                    restore_policy: pal_core::RestorePolicy::LeaveCursorAtBottom,
                    restore_mode: RestoreMode::RestoreLastPalDrawn,
                },
                clear_policy: ClearPolicy::ClearScreen,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
                next: None,
                wait_key: None,
                prompt_placement: PromptPlacement::NewLine,
            });
            persist_text_object(cwd, text_object);

            let output = run_args(
                &[
                    "pal",
                    "play",
                    "anim-screen",
                    "--animate",
                    "--frames",
                    "2",
                    "--execute-target",
                ],
                cwd,
            )
            .expect("animate execute-target play");

            assert_eq!(output, vec!["\u{1b}[2J\u{1b}[Hhello\u{1b}[2J\u{1b}[Hhello"]);
        });
    }

    #[test]
    fn play_animate_clear_each_frame_only_affects_execute_target_path() {
        with_test_env("play-animate-clear-each-frame", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let without_target = run_args(
                &[
                    "pal",
                    "play",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--animate",
                    "--frames",
                    "2",
                    "--clear-each-frame",
                ],
                cwd,
            )
            .expect("animate play without target");
            let with_target = run_args(
                &[
                    "pal",
                    "play",
                    "--text",
                    "hello",
                    "--colorpack",
                    "warmpack",
                    "--animate",
                    "--frames",
                    "2",
                    "--execute-target",
                    "--clear-each-frame",
                ],
                cwd,
            )
            .expect("animate play with target");

            assert_eq!(without_target, vec!["hello\nhello"]);
            assert_eq!(
                with_target,
                vec!["\u{1b}[2J\u{1b}[Hhello\u{1b}[2J\u{1b}[Hhello"]
            );
        });
    }

    #[test]
    fn play_execute_target_emits_cursor_relative_offset_ansi() {
        with_test_env("play-execute-target-relative-cursor", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("cursor-obj", "hello", "warmpack");
            text_object.run_spec = Some(RunSpec {
                animation_style: None,
                duration_ms: None,
                duration_mode: pal_core::DurationMode::Fixed,
                interrupt_policy: InterruptPolicy::None,
                render_target: RenderTarget {
                    anchor: Anchor::Cursor,
                    offset: 2,
                    width_mode: WidthMode::Full,
                    height_mode: HeightMode::Auto,
                    clip_policy: ClipPolicy::Clip,
                    clear_policy: ClearPolicy::None,
                    restore_policy: pal_core::RestorePolicy::LeaveCursorAtBottom,
                    restore_mode: RestoreMode::RestoreLastPalDrawn,
                },
                clear_policy: ClearPolicy::None,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
                next: None,
                wait_key: None,
                prompt_placement: PromptPlacement::NewLine,
            });
            persist_text_object(cwd, text_object);

            let execute_output = run_args(&["pal", "play", "cursor-obj", "--execute-target"], cwd)
                .expect("execute-target play");

            assert_eq!(execute_output, vec!["\u{1b}[2Bhello"]);
        });
    }

    #[test]
    fn play_execute_target_emits_clear_screen_only_when_requested() {
        with_test_env("play-execute-target-clearscreen", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("screen-obj", "hello", "warmpack");
            text_object.run_spec = Some(RunSpec {
                animation_style: None,
                duration_ms: None,
                duration_mode: pal_core::DurationMode::Fixed,
                interrupt_policy: InterruptPolicy::None,
                render_target: RenderTarget {
                    anchor: Anchor::Cursor,
                    offset: 0,
                    width_mode: WidthMode::Full,
                    height_mode: HeightMode::Auto,
                    clip_policy: ClipPolicy::Clip,
                    clear_policy: ClearPolicy::ClearScreen,
                    restore_policy: pal_core::RestorePolicy::RestoreCursor,
                    restore_mode: RestoreMode::RestoreLastPalDrawn,
                },
                clear_policy: ClearPolicy::ClearScreen,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
                next: None,
                wait_key: None,
                prompt_placement: PromptPlacement::NewLine,
            });
            persist_text_object(cwd, text_object);

            let normal_output = run_args(&["pal", "play", "screen-obj"], cwd).expect("normal play");
            let execute_output = run_args(&["pal", "play", "screen-obj", "--execute-target"], cwd)
                .expect("execute-target play");

            assert_eq!(normal_output, vec!["hello"]);
            assert_eq!(execute_output, vec!["\u{1b}[2J\u{1b}[Hhello"]);
        });
    }

    #[test]
    fn play_execute_target_executes_simple_clear_rect_only_when_supported() {
        with_test_env("play-execute-target-clear-rect", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("rect-obj", "hello\nthere", "warmpack");
            text_object.run_spec = Some(RunSpec {
                animation_style: None,
                duration_ms: None,
                duration_mode: pal_core::DurationMode::Fixed,
                interrupt_policy: InterruptPolicy::None,
                render_target: RenderTarget {
                    anchor: Anchor::Cursor,
                    offset: 0,
                    width_mode: WidthMode::Full,
                    height_mode: HeightMode::Lines(2),
                    clip_policy: ClipPolicy::Clip,
                    clear_policy: ClearPolicy::ClearRect,
                    restore_policy: pal_core::RestorePolicy::LeaveCursorAtBottom,
                    restore_mode: RestoreMode::RestoreLastPalDrawn,
                },
                clear_policy: ClearPolicy::ClearRect,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
                next: None,
                wait_key: None,
                prompt_placement: PromptPlacement::NewLine,
            });
            persist_text_object(cwd, text_object);

            let execute_output = run_args(&["pal", "play", "rect-obj", "--execute-target"], cwd)
                .expect("execute-target play");
            let debug_output = run_args(
                &[
                    "pal",
                    "play",
                    "rect-obj",
                    "--execute-target",
                    "--debug-plan",
                ],
                cwd,
            )
            .expect("debug execute-target play");
            let debug_json: serde_json::Value =
                serde_json::from_str(&debug_output[0]).expect("parse debug json");

            assert_eq!(
                execute_output,
                vec!["\u{1b}[2K\u{1b}[1B\r\u{1b}[2K\u{1b}[1A\rhello\nthere"]
            );
            assert_eq!(
                debug_json["frames"][0]["clear_execution"],
                "executed_clear_rect(lines=2)"
            );
            assert_eq!(
                debug_json["frames"][0]["restore_execution"],
                "deferred(LeaveCursorAtBottom/RestoreLastPalDrawn)"
            );
        });
    }

    #[test]
    fn play_execute_target_leaves_unsupported_clear_and_restore_deferred() {
        with_test_env("play-execute-target-deferred", |cwd| {
            let paths = ProjectPaths::from_cwd(cwd).expect("paths");
            write_settings(
                &paths.settings_file,
                &pal_core::Settings {
                    force_tier: Some(CapabilityTierName::Plain),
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

            let mut text_object = minimal_text_object("deferred-obj", "hello", "warmpack");
            text_object.run_spec = Some(RunSpec {
                animation_style: None,
                duration_ms: None,
                duration_mode: pal_core::DurationMode::Fixed,
                interrupt_policy: InterruptPolicy::None,
                render_target: RenderTarget {
                    anchor: Anchor::Prompt,
                    offset: 1,
                    width_mode: WidthMode::Columns(8),
                    height_mode: HeightMode::Lines(1),
                    clip_policy: ClipPolicy::Clip,
                    clear_policy: ClearPolicy::ClearRect,
                    restore_policy: pal_core::RestorePolicy::BackToPrompt,
                    restore_mode: RestoreMode::AttemptBufferCapture,
                },
                clear_policy: ClearPolicy::ClearRect,
                restore_mode: RestoreMode::AttemptBufferCapture,
                next: None,
                wait_key: None,
                prompt_placement: PromptPlacement::NewLine,
            });
            persist_text_object(cwd, text_object);

            let execute_output =
                run_args(&["pal", "play", "deferred-obj", "--execute-target"], cwd)
                    .expect("execute-target play");
            let debug_output = run_args(
                &[
                    "pal",
                    "play",
                    "deferred-obj",
                    "--execute-target",
                    "--debug-plan",
                ],
                cwd,
            )
            .expect("debug execute-target play");
            let debug_json: serde_json::Value =
                serde_json::from_str(&debug_output[0]).expect("parse debug json");

            assert_eq!(execute_output, vec!["hello"]);
            assert_eq!(debug_json["execute_target"], true);
            assert_eq!(
                debug_json["frames"][0]["cursor_execution"],
                "deferred(prompt anchor placement requires prompt tracking and is not executed yet)"
            );
            assert_eq!(
                debug_json["frames"][0]["clear_execution"],
                "deferred(ClearRect)"
            );
            assert_eq!(
                debug_json["frames"][0]["restore_execution"],
                "deferred(BackToPrompt/AttemptBufferCapture)"
            );
            assert!(
                debug_json["frames"][0]["deferred_execution_notes"]
                    .as_array()
                    .expect("deferred notes array")
                    .iter()
                    .any(|note| note
                        .as_str()
                        .expect("note string")
                        .contains("clear policy `ClearRect` is deferred"))
            );
            assert!(!execute_output[0].contains("[J"));
            assert!(!execute_output[0].contains("[H"));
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
