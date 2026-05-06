use std::{
    io::{self, Write},
    thread,
    time::Duration,
};

use crossterm::{
    event::{Event, KeyCode, KeyEventKind, KeyModifiers, poll, read},
    terminal::{disable_raw_mode, enable_raw_mode},
};
use pal_core::{
    Anchor, ClearPolicy, HeightMode, RenderTarget, RestoreMode, RestorePolicy, WidthMode,
};
use pal_render::{
    ClearPlan, RenderArea, RenderFrame, RenderPlacement, RenderScene, RestorePlan,
    render_frame_to_ansi,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeRestoreRequest {
    pub policy: RestorePolicy,
    pub mode: RestoreMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeCursorAction {
    None,
    ExecutedTop { row: u16, offset: i32 },
    ExecutedRelative { offset: i32 },
    Deferred { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeClearAction {
    None,
    ExecutedClearScreen,
    ExecutedClearRect { lines: u16 },
    Deferred(ClearPolicy),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeRestoreAction {
    None,
    Deferred(RuntimeRestoreRequest),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeFramePlan {
    pub output: String,
    pub output_preview: String,
    pub target_area: RenderArea,
    pub requested_clear_policy: ClearPolicy,
    pub requested_restore: Option<RuntimeRestoreRequest>,
    pub cursor_action: RuntimeCursorAction,
    pub clear_action: RuntimeClearAction,
    pub restore_action: RuntimeRestoreAction,
    pub deferred_execution_notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePlan {
    pub output: String,
    pub output_preview: String,
    pub frames: Vec<RuntimeFramePlan>,
    pub deferred_execution_notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeAnimationConfig {
    pub frame_count: u16,
    pub requested_fps: Option<u16>,
    pub effective_fps: u16,
    pub max_fps: u16,
    pub execute_target: bool,
    pub frame_separator: String,
    pub clear_each_frame: bool,
    pub clear_each_frame_effective: bool,
    pub preview_requested: bool,
    pub loop_requested: bool,
    pub loop_effective: bool,
    pub preview_controls_enabled: bool,
    pub raw_mode_required: bool,
    pub stop_on_key_enabled: bool,
    pub fps_capped_by_settings_max: bool,
    pub hide_cursor: bool,
    pub randomizer_enabled: bool,
    pub randomize_on_start: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeAnimationOutput {
    pub output: String,
    pub frame_outputs: Vec<String>,
    pub forced_clear_screen_frames: Vec<bool>,
    pub config: RuntimeAnimationConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RuntimeAnimationWriteReport {
    frames_written: u16,
    stopped_on_key: bool,
    randomize_requested: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewControlDecision {
    Stop,
    Randomize,
    Continue,
    StayPaused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WaitDecision {
    Continue,
    Stop,
    Randomize,
}

pub fn plan_frame_once(frame: &RenderFrame) -> RuntimeFramePlan {
    plan_frame_for_target_execution(frame, false)
}

pub fn plan_scene_once(scene: &RenderScene) -> RuntimePlan {
    plan_scene_for_target_execution(scene, false)
}

pub fn plan_frame_for_target_execution(
    frame: &RenderFrame,
    execute_target: bool,
) -> RuntimeFramePlan {
    let output_preview = render_frame_to_ansi(frame);
    let cursor_action = cursor_action_for_placement(&frame.placement, execute_target);
    let clear_action = clear_action_for_frame(frame, &cursor_action, execute_target);
    let restore_action = restore_action_for_placement(&frame.placement);
    let execution_prefix = execution_prefix_for_frame(&cursor_action, &clear_action);

    RuntimeFramePlan {
        output: format!("{execution_prefix}{output_preview}"),
        output_preview,
        target_area: frame.placement.area.clone(),
        requested_clear_policy: clear_policy_from_plan(&frame.placement.clear_plan),
        requested_restore: restore_request_from_plan(&frame.placement.restore_plan),
        cursor_action: cursor_action.clone(),
        clear_action: clear_action.clone(),
        restore_action: restore_action.clone(),
        deferred_execution_notes: deferred_notes_for_placement(
            &frame.placement,
            &cursor_action,
            &clear_action,
            &restore_action,
        ),
    }
}

pub fn plan_scene_for_target_execution(scene: &RenderScene, execute_target: bool) -> RuntimePlan {
    let frames = scene
        .frames
        .iter()
        .map(|frame| plan_frame_for_target_execution(frame, execute_target))
        .collect::<Vec<_>>();
    RuntimePlan {
        output: frames
            .iter()
            .map(|frame| frame.output.as_str())
            .collect::<String>(),
        output_preview: frames
            .iter()
            .map(|frame| frame.output_preview.as_str())
            .collect::<String>(),
        deferred_execution_notes: frames
            .iter()
            .flat_map(|frame| frame.deferred_execution_notes.iter().cloned())
            .collect(),
        frames,
    }
}

pub fn serialize_frame_once(frame: &RenderFrame) -> String {
    plan_frame_once(frame).output
}

pub fn serialize_scene_once(scene: &RenderScene) -> String {
    plan_scene_once(scene).output
}

pub fn execute_frame_once(frame: &RenderFrame) -> String {
    plan_frame_for_target_execution(frame, true).output
}

pub fn execute_scene_once(scene: &RenderScene) -> String {
    plan_scene_for_target_execution(scene, true).output
}

pub fn write_frame_once<W: Write>(frame: &RenderFrame, mut writer: W) -> io::Result<()> {
    writer.write_all(serialize_frame_once(frame).as_bytes())
}

pub fn write_scene_once<W: Write>(scene: &RenderScene, mut writer: W) -> io::Result<()> {
    writer.write_all(serialize_scene_once(scene).as_bytes())
}

pub fn plan_animation_config(
    frame_count: u16,
    requested_fps: Option<u16>,
    max_fps: u16,
    execute_target: bool,
    frame_separator: impl Into<String>,
    clear_each_frame: bool,
    preview_requested: bool,
    loop_requested: bool,
    preview_controls_enabled: bool,
    hide_cursor: bool,
    randomize_on_start: bool,
) -> RuntimeAnimationConfig {
    let frame_count = frame_count.max(1);
    let requested_fps = requested_fps.filter(|fps| *fps > 0);
    let requested_or_default_fps = requested_fps.unwrap_or(max_fps).max(1);
    let effective_fps = requested_or_default_fps.min(max_fps).max(1);
    let fps_capped_by_settings_max = requested_or_default_fps > max_fps;
    let clear_each_frame_effective = execute_target && clear_each_frame;
    let loop_effective = preview_requested && loop_requested;
    let preview_controls_enabled = preview_requested && preview_controls_enabled;
    let randomizer_enabled = preview_controls_enabled;
    let raw_mode_required = preview_requested;
    let stop_on_key_enabled = preview_requested;

    RuntimeAnimationConfig {
        frame_count,
        requested_fps,
        effective_fps,
        max_fps,
        execute_target,
        frame_separator: frame_separator.into(),
        clear_each_frame,
        clear_each_frame_effective,
        preview_requested,
        loop_requested,
        loop_effective,
        preview_controls_enabled,
        raw_mode_required,
        stop_on_key_enabled,
        fps_capped_by_settings_max,
        hide_cursor,
        randomizer_enabled,
        randomize_on_start,
    }
}

pub fn execute_scene_frames(
    scenes: &[RenderScene],
    config: &RuntimeAnimationConfig,
) -> RuntimeAnimationOutput {
    let mut output = String::new();
    let mut frame_outputs = Vec::with_capacity(scenes.len());
    let mut forced_clear_screen_frames = Vec::with_capacity(scenes.len());

    if config.hide_cursor {
        output.push_str("\u{1b}[?25l");
    }
    for (index, scene) in scenes.iter().enumerate() {
        if index > 0 {
            output.push_str(&config.frame_separator);
        }
        let (frame_output, forced_clear_screen) = scene_output_for_animation(scene, config);
        output.push_str(&frame_output);
        frame_outputs.push(frame_output);
        forced_clear_screen_frames.push(forced_clear_screen);
    }
    if config.hide_cursor {
        output.push_str("\u{1b}[?25h");
    }

    RuntimeAnimationOutput {
        output,
        frame_outputs,
        forced_clear_screen_frames,
        config: config.clone(),
    }
}

pub fn write_scene_frames<W: Write>(
    scenes: &[RenderScene],
    config: &RuntimeAnimationConfig,
    writer: W,
) -> io::Result<()> {
    write_scene_frames_internal(scenes, config, writer, false, |frame_delay| {
        thread::sleep(frame_delay);
        Ok(WaitDecision::Continue)
    })?;
    Ok(())
}

pub fn write_scene_frames_preview<W: Write>(
    scenes: &[RenderScene],
    config: &RuntimeAnimationConfig,
    writer: W,
) -> io::Result<bool> {
    let _raw_mode_guard = RawModeGuard::acquire()?;
    let mut paused = false;
    let report = write_scene_frames_internal(
        scenes,
        config,
        writer,
        config.loop_effective,
        |frame_delay| {
            loop {
                if poll(frame_delay)? {
                    if !config.preview_controls_enabled {
                        let _ = read()?;
                        return Ok(WaitDecision::Stop);
                    }
                    let event = read()?;
                    match preview_control_decision(event, &mut paused) {
                        PreviewControlDecision::Stop => return Ok(WaitDecision::Stop),
                        PreviewControlDecision::Randomize => return Ok(WaitDecision::Randomize),
                        PreviewControlDecision::Continue => return Ok(WaitDecision::Continue),
                        PreviewControlDecision::StayPaused => continue,
                    }
                } else if paused {
                    continue;
                } else {
                    return Ok(WaitDecision::Continue);
                }
            }
        },
    )?;
    Ok(report.randomize_requested)
}

fn preview_control_decision(event: Event, paused: &mut bool) -> PreviewControlDecision {
    let Event::Key(key_event) = event else {
        return if *paused {
            PreviewControlDecision::StayPaused
        } else {
            PreviewControlDecision::Continue
        };
    };

    if key_event.kind != KeyEventKind::Press {
        return if *paused {
            PreviewControlDecision::StayPaused
        } else {
            PreviewControlDecision::Continue
        };
    }

    let is_ctrl_c = matches!(key_event.code, KeyCode::Char('c') | KeyCode::Char('C'))
        && key_event.modifiers.contains(KeyModifiers::CONTROL);
    let is_quit_key = matches!(
        key_event.code,
        KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q')
    );
    if is_ctrl_c || is_quit_key {
        return PreviewControlDecision::Stop;
    }

    if key_event.code == KeyCode::Char(' ') {
        *paused = !*paused;
        return if *paused {
            PreviewControlDecision::StayPaused
        } else {
            PreviewControlDecision::Continue
        };
    }
    if matches!(key_event.code, KeyCode::Char('r') | KeyCode::Char('R')) {
        return PreviewControlDecision::Randomize;
    }

    if *paused {
        PreviewControlDecision::StayPaused
    } else {
        PreviewControlDecision::Continue
    }
}

fn write_scene_frames_internal<W: Write, F>(
    scenes: &[RenderScene],
    config: &RuntimeAnimationConfig,
    mut writer: W,
    loop_forever: bool,
    mut wait_or_stop: F,
) -> io::Result<RuntimeAnimationWriteReport>
where
    F: FnMut(Duration) -> io::Result<WaitDecision>,
{
    let frame_delay = Duration::from_secs_f64(1.0 / f64::from(config.effective_fps));
    let mut report = RuntimeAnimationWriteReport {
        frames_written: 0,
        stopped_on_key: false,
        randomize_requested: false,
    };

    if config.hide_cursor {
        writer.write_all(b"\x1b[?25l")?;
        writer.flush()?;
    }

    let result = (|| -> io::Result<RuntimeAnimationWriteReport> {
        if loop_forever {
            if scenes.is_empty() {
                return Ok(report);
            }

            let mut scene_index = 0usize;
            loop {
                if report.frames_written > 0 {
                    writer.write_all(config.frame_separator.as_bytes())?;
                }
                writer.write_all(
                    scene_output_for_animation(&scenes[scene_index], config)
                        .0
                        .as_bytes(),
                )?;
                writer.flush()?;
                report.frames_written = report.frames_written.saturating_add(1);

                match wait_or_stop(frame_delay)? {
                    WaitDecision::Continue => {}
                    WaitDecision::Stop => {
                        report.stopped_on_key = true;
                        break;
                    }
                    WaitDecision::Randomize => {
                        report.stopped_on_key = true;
                        report.randomize_requested = true;
                        break;
                    }
                }
                scene_index = (scene_index + 1) % scenes.len();
            }
            return Ok(report);
        }

        for (index, scene) in scenes.iter().enumerate() {
            if index > 0 {
                writer.write_all(config.frame_separator.as_bytes())?;
            }
            writer.write_all(scene_output_for_animation(scene, config).0.as_bytes())?;
            writer.flush()?;
            report.frames_written = report.frames_written.saturating_add(1);

            if index + 1 < scenes.len() {
                match wait_or_stop(frame_delay)? {
                    WaitDecision::Continue => {}
                    WaitDecision::Stop => {
                        report.stopped_on_key = true;
                        break;
                    }
                    WaitDecision::Randomize => {
                        report.stopped_on_key = true;
                        report.randomize_requested = true;
                        break;
                    }
                }
            }
        }
        Ok(report)
    })();

    if config.hide_cursor {
        let show_result = writer.write_all(b"\x1b[?25h").and_then(|_| writer.flush());
        match (result, show_result) {
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(error),
            (Ok(report), Ok(())) => Ok(report),
        }
    } else {
        result
    }
}

struct RawModeGuard;

impl RawModeGuard {
    fn acquire() -> io::Result<Self> {
        enable_raw_mode()?;
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
    }
}

fn cursor_action_for_placement(
    placement: &RenderPlacement,
    execute_target: bool,
) -> RuntimeCursorAction {
    let default_area = RenderArea::from(&RenderTarget::default());
    let area = &placement.area;

    if !execute_target {
        if area == &default_area {
            return RuntimeCursorAction::None;
        }
        return RuntimeCursorAction::Deferred {
            reason: "render-target placement is deferred until target execution is enabled"
                .to_string(),
        };
    }

    if let Some(reason) = deferred_placement_reason(area) {
        return RuntimeCursorAction::Deferred { reason };
    }

    match area.anchor {
        Anchor::Top => RuntimeCursorAction::ExecutedTop {
            row: area.offset.saturating_add(1) as u16,
            offset: area.offset,
        },
        Anchor::Cursor if area.offset == 0 => RuntimeCursorAction::None,
        Anchor::Cursor => RuntimeCursorAction::ExecutedRelative {
            offset: area.offset,
        },
        Anchor::Prompt => RuntimeCursorAction::Deferred {
            reason: "prompt anchor placement requires prompt tracking and is not executed yet"
                .to_string(),
        },
    }
}

fn clear_action_for_frame(
    frame: &RenderFrame,
    cursor_action: &RuntimeCursorAction,
    execute_target: bool,
) -> RuntimeClearAction {
    match clear_policy_from_plan(&frame.placement.clear_plan) {
        ClearPolicy::None => RuntimeClearAction::None,
        ClearPolicy::ClearScreen if execute_target => RuntimeClearAction::ExecutedClearScreen,
        ClearPolicy::ClearRect if execute_target => {
            clear_rect_action_for_frame(frame, cursor_action)
        }
        other => RuntimeClearAction::Deferred(other),
    }
}

fn clear_rect_action_for_frame(
    frame: &RenderFrame,
    cursor_action: &RuntimeCursorAction,
) -> RuntimeClearAction {
    if matches!(cursor_action, RuntimeCursorAction::Deferred { .. }) {
        return RuntimeClearAction::Deferred(ClearPolicy::ClearRect);
    }

    if !matches!(frame.placement.area.width_mode, WidthMode::Full) {
        return RuntimeClearAction::Deferred(ClearPolicy::ClearRect);
    }

    let lines = match frame.placement.area.height_mode {
        HeightMode::Auto => match u16::try_from(frame.lines.len()) {
            Ok(lines) if lines > 0 => lines,
            _ => return RuntimeClearAction::Deferred(ClearPolicy::ClearRect),
        },
        HeightMode::Lines(lines) if lines > 0 => lines,
        HeightMode::Lines(_) | HeightMode::Range { .. } => {
            return RuntimeClearAction::Deferred(ClearPolicy::ClearRect);
        }
    };

    RuntimeClearAction::ExecutedClearRect { lines }
}

fn restore_action_for_placement(placement: &RenderPlacement) -> RuntimeRestoreAction {
    match restore_request_from_plan(&placement.restore_plan) {
        Some(request) => RuntimeRestoreAction::Deferred(request),
        None => RuntimeRestoreAction::None,
    }
}

fn execution_prefix_for_frame(
    cursor_action: &RuntimeCursorAction,
    clear_action: &RuntimeClearAction,
) -> String {
    let mut prefix = String::new();
    prefix.push_str(ansi_prefix_for_clear_action(clear_action));
    prefix.push_str(&ansi_prefix_for_cursor_action(cursor_action));
    prefix.push_str(&ansi_prefix_for_clear_rect(clear_action));
    prefix
}

fn scene_output_for_animation(
    scene: &RenderScene,
    config: &RuntimeAnimationConfig,
) -> (String, bool) {
    if !config.execute_target {
        return (serialize_scene_once(scene), false);
    }

    let plan = plan_scene_for_target_execution(scene, true);
    let forced_clear_screen = config.clear_each_frame_effective
        && !plan.frames.iter().any(|frame| {
            matches!(
                frame.clear_action,
                RuntimeClearAction::ExecutedClearScreen
                    | RuntimeClearAction::ExecutedClearRect { .. }
            )
        });

    if forced_clear_screen {
        (format!("\u{1b}[2J\u{1b}[H{}", plan.output), true)
    } else {
        (plan.output, false)
    }
}

fn ansi_prefix_for_clear_action(action: &RuntimeClearAction) -> &'static str {
    match action {
        RuntimeClearAction::ExecutedClearScreen => "\u{1b}[2J\u{1b}[H",
        _ => "",
    }
}

fn ansi_prefix_for_cursor_action(action: &RuntimeCursorAction) -> String {
    match action {
        RuntimeCursorAction::None => String::new(),
        RuntimeCursorAction::ExecutedTop { row, .. } => format!("\u{1b}[{row};1H"),
        RuntimeCursorAction::ExecutedRelative { offset } if *offset < 0 => {
            format!("\u{1b}[{}A", offset.unsigned_abs())
        }
        RuntimeCursorAction::ExecutedRelative { offset } if *offset > 0 => {
            format!("\u{1b}[{}B", offset)
        }
        RuntimeCursorAction::ExecutedRelative { .. } | RuntimeCursorAction::Deferred { .. } => {
            String::new()
        }
    }
}

fn ansi_prefix_for_clear_rect(action: &RuntimeClearAction) -> String {
    match action {
        RuntimeClearAction::ExecutedClearRect { lines } => clear_rect_ansi(*lines),
        _ => String::new(),
    }
}

fn clear_rect_ansi(lines: u16) -> String {
    if lines == 0 {
        return String::new();
    }

    let mut prefix = String::new();
    for line_index in 0..lines {
        prefix.push_str("\u{1b}[2K");
        if line_index + 1 < lines {
            prefix.push_str("\u{1b}[1B\r");
        }
    }

    if lines > 1 {
        prefix.push_str(&format!("\u{1b}[{}A", lines - 1));
    }
    prefix.push('\r');
    prefix
}

fn clear_policy_from_plan(plan: &ClearPlan) -> ClearPolicy {
    match plan {
        ClearPlan::None => ClearPolicy::None,
        ClearPlan::Deferred(policy) => policy.clone(),
    }
}

fn restore_request_from_plan(plan: &RestorePlan) -> Option<RuntimeRestoreRequest> {
    match plan {
        RestorePlan::None => None,
        RestorePlan::Deferred { policy, mode } => Some(RuntimeRestoreRequest {
            policy: policy.clone(),
            mode: mode.clone(),
        }),
    }
}

fn deferred_placement_reason(area: &RenderArea) -> Option<String> {
    if matches!(area.anchor, Anchor::Prompt) {
        return Some(
            "prompt anchor placement requires prompt tracking and is not executed yet".to_string(),
        );
    }

    if matches!(area.width_mode, WidthMode::Range { .. }) {
        return Some(
            "horizontal range placement requires column control and is not executed yet"
                .to_string(),
        );
    }

    if matches!(area.height_mode, HeightMode::Range { .. }) {
        return Some(
            "height range placement requires sub-area tracking and is not executed yet".to_string(),
        );
    }

    if matches!(area.anchor, Anchor::Top) && area.offset < 0 {
        return Some("top anchor placement does not support negative offsets".to_string());
    }

    None
}

fn deferred_notes_for_placement(
    placement: &RenderPlacement,
    cursor_action: &RuntimeCursorAction,
    clear_action: &RuntimeClearAction,
    restore_action: &RuntimeRestoreAction,
) -> Vec<String> {
    let mut notes = Vec::new();
    let default_placement = RenderPlacement::from(&RenderTarget::default());

    if let RuntimeCursorAction::Deferred { reason } = cursor_action {
        notes.push(format!("render-target placement is deferred; {reason}"));
    }

    if placement.clear_plan != default_placement.clear_plan
        && let RuntimeClearAction::Deferred(policy) = clear_action
    {
        notes.push(format!("clear policy `{policy:?}` is deferred"));
    }

    if placement.restore_plan != default_placement.restore_plan
        && let RuntimeRestoreAction::Deferred(request) = restore_action
    {
        notes.push(format!(
            "restore request `{policy:?}` / `{mode:?}` is deferred",
            policy = request.policy,
            mode = request.mode,
        ));
    }

    notes
}

#[cfg(test)]
mod tests {
    use std::io;

    use crossterm::event::{Event, KeyCode, KeyModifiers};
    use pal_core::{
        Anchor, CapabilityTierName, ClearPolicy, HandoffNeighborResolution, HeightMode,
        MaterializedDocument, OverflowFragment, OverflowFragmentKind, OverflowMode,
        PlaceholderOverflowApplication, RestoreMode, RestorePolicy, ScopeOverflowApplication, Span,
        WidthMode,
    };
    use pal_render::{
        RenderPlacement, TextFrameSpec, compose_materialized_scene, compose_text_scene,
    };

    use super::{
        PreviewControlDecision, RuntimeClearAction, RuntimeCursorAction, RuntimeRestoreAction,
        RuntimeRestoreRequest, WaitDecision, execute_scene_frames, execute_scene_once,
        plan_animation_config, plan_frame_for_target_execution, plan_frame_once,
        plan_scene_for_target_execution, plan_scene_once, preview_control_decision,
        serialize_frame_once, serialize_scene_once, write_scene_frames_internal, write_scene_once,
    };

    fn sample_span() -> Span {
        Span {
            start: 0,
            end: 0,
            start_line: 0,
            end_line: 0,
        }
    }

    #[test]
    fn serializes_scene_once_to_single_string() {
        let scene = compose_materialized_scene(
            &MaterializedDocument {
                expanded_source: "hello".to_string(),
                original_lines: vec!["hello".to_string()],
                output_lines: vec!["hello".to_string()],
                operations: Vec::new(),
                scope_outputs: Vec::new(),
                overflow_applications: Vec::new(),
                diagnostics: Vec::new(),
                overflow_mode: OverflowMode::Clip,
            },
            RenderPlacement::from(&pal_core::RenderTarget::default()),
            CapabilityTierName::Plain,
            None,
            None,
            true,
        );

        assert_eq!(serialize_scene_once(&scene), "hello");
        assert_eq!(serialize_frame_once(&scene.frames[0]), "hello");
    }

    #[test]
    fn writing_scene_once_emits_same_content() {
        let scene = compose_materialized_scene(
            &MaterializedDocument {
                expanded_source: "hello".to_string(),
                original_lines: vec!["hello".to_string()],
                output_lines: vec!["hello".to_string()],
                operations: Vec::new(),
                scope_outputs: Vec::new(),
                overflow_applications: Vec::new(),
                diagnostics: Vec::new(),
                overflow_mode: OverflowMode::Clip,
            },
            RenderPlacement::from(&pal_core::RenderTarget::default()),
            CapabilityTierName::Plain,
            None,
            None,
            true,
        );

        let mut bytes = Vec::new();
        write_scene_once(&scene, &mut bytes).expect("write succeeds");

        assert_eq!(String::from_utf8(bytes).expect("utf8"), "hello");
    }

    #[test]
    fn deferred_overflow_metadata_survives_scene_serialization_without_execution() {
        let overflow_applications = vec![ScopeOverflowApplication {
            scope_id: 7,
            target_range: sample_span(),
            placeholders: vec![PlaceholderOverflowApplication::Handoff(
                pal_core::HandoffOverflowApplication {
                    placeholder_key: "name".to_string(),
                    pending: vec![OverflowFragment {
                        kind: OverflowFragmentKind::ExtraLine,
                        source_line_index: 1,
                        source_column: 0,
                        value: "carry".to_string(),
                    }],
                    neighbor_resolution: HandoffNeighborResolution::Deferred,
                },
            )],
        }];
        let scene = compose_materialized_scene(
            &MaterializedDocument {
                expanded_source: "preview".to_string(),
                original_lines: vec!["preview".to_string()],
                output_lines: vec!["preview".to_string()],
                operations: Vec::new(),
                scope_outputs: Vec::new(),
                overflow_applications: overflow_applications.clone(),
                diagnostics: Vec::new(),
                overflow_mode: OverflowMode::Handoff,
            },
            RenderPlacement::from(&pal_core::RenderTarget::default()),
            CapabilityTierName::Plain,
            None,
            None,
            true,
        );

        assert_eq!(serialize_scene_once(&scene), "preview");
        assert_eq!(scene.frames[0].overflow_mode, Some(OverflowMode::Handoff));
        assert_eq!(scene.frames[0].overflow_applications, overflow_applications);
    }

    #[test]
    fn default_plain_write_plan_is_unchanged() {
        let scene = compose_materialized_scene(
            &MaterializedDocument {
                expanded_source: "hello".to_string(),
                original_lines: vec!["hello".to_string()],
                output_lines: vec!["hello".to_string()],
                operations: Vec::new(),
                scope_outputs: Vec::new(),
                overflow_applications: Vec::new(),
                diagnostics: Vec::new(),
                overflow_mode: OverflowMode::Clip,
            },
            RenderPlacement::from(&pal_core::RenderTarget::default()),
            CapabilityTierName::Plain,
            None,
            None,
            true,
        );

        let plan = plan_scene_once(&scene);

        assert_eq!(plan.output, "hello");
        assert_eq!(plan.output_preview, "hello");
        assert_eq!(serialize_scene_once(&scene), "hello");
        assert_eq!(plan.frames.len(), 1);
        assert!(plan.frames[0].deferred_execution_notes.is_empty());
    }

    #[test]
    fn render_target_metadata_becomes_runtime_plan() {
        let scene = compose_text_scene(&TextFrameSpec {
            text: "targeted".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Prompt,
                offset: 2,
                width_mode: WidthMode::Columns(20),
                height_mode: HeightMode::Lines(3),
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::None,
                restore_policy: RestorePolicy::LeaveCursorAtBottom,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
            }),
            overflow_applications: Vec::new(),
        });

        let plan = plan_scene_once(&scene);

        assert_eq!(plan.output, "targeted");
        assert_eq!(plan.output_preview, "targeted");
        assert_eq!(plan.frames[0].target_area.anchor, Anchor::Prompt);
        assert_eq!(plan.frames[0].target_area.offset, 2);
        assert_eq!(
            plan.frames[0].target_area.width_mode,
            WidthMode::Columns(20)
        );
        assert_eq!(plan.frames[0].target_area.height_mode, HeightMode::Lines(3));
        assert_eq!(
            plan.frames[0].cursor_action,
            RuntimeCursorAction::Deferred {
                reason: "render-target placement is deferred until target execution is enabled"
                    .to_string(),
            }
        );
        assert!(
            plan.deferred_execution_notes
                .iter()
                .any(|note| note.contains("render-target placement is deferred"))
        );
    }

    #[test]
    fn clear_and_restore_requests_are_preserved_as_deferred_notes() {
        let frame = compose_text_scene(&TextFrameSpec {
            text: "notes".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Cursor,
                offset: 0,
                width_mode: WidthMode::Full,
                height_mode: HeightMode::Auto,
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::ClearRect,
                restore_policy: RestorePolicy::BackToPrompt,
                restore_mode: RestoreMode::AttemptBufferCapture,
            }),
            overflow_applications: Vec::new(),
        })
        .frames
        .remove(0);

        let plan = plan_frame_once(&frame);

        assert_eq!(plan.requested_clear_policy, ClearPolicy::ClearRect);
        assert_eq!(
            plan.clear_action,
            RuntimeClearAction::Deferred(ClearPolicy::ClearRect)
        );
        assert_eq!(
            plan.requested_restore,
            Some(RuntimeRestoreRequest {
                policy: RestorePolicy::BackToPrompt,
                mode: RestoreMode::AttemptBufferCapture,
            })
        );
        assert_eq!(
            plan.restore_action,
            RuntimeRestoreAction::Deferred(RuntimeRestoreRequest {
                policy: RestorePolicy::BackToPrompt,
                mode: RestoreMode::AttemptBufferCapture,
            })
        );
        assert!(
            plan.deferred_execution_notes
                .iter()
                .any(|note| note.contains("clear policy `ClearRect` is deferred"))
        );
        assert!(plan.deferred_execution_notes.iter().any(|note| {
            note.contains("restore request `BackToPrompt` / `AttemptBufferCapture` is deferred")
        }));
    }

    #[test]
    fn runtime_plan_emits_no_cursor_control_sequences() {
        let frame = compose_text_scene(&TextFrameSpec {
            text: "plain".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Prompt,
                offset: 4,
                width_mode: WidthMode::Columns(10),
                height_mode: HeightMode::Lines(2),
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::ClearScreen,
                restore_policy: RestorePolicy::RestoreCursor,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
            }),
            overflow_applications: Vec::new(),
        })
        .frames
        .remove(0);

        let plan = plan_frame_once(&frame);

        assert_eq!(plan.output, "plain");
        assert_eq!(plan.output_preview, "plain");
        assert!(!plan.output.contains('\u{1b}'));
    }

    #[test]
    fn executes_top_anchor_cursor_placement_when_target_execution_is_enabled() {
        let frame = compose_text_scene(&TextFrameSpec {
            text: "top".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Top,
                offset: 2,
                width_mode: WidthMode::Full,
                height_mode: HeightMode::Auto,
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::None,
                restore_policy: RestorePolicy::LeaveCursorAtBottom,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
            }),
            overflow_applications: Vec::new(),
        })
        .frames
        .remove(0);

        let plan = plan_frame_for_target_execution(&frame, true);

        assert_eq!(plan.output, "\u{1b}[3;1Htop");
        assert_eq!(
            plan.cursor_action,
            RuntimeCursorAction::ExecutedTop { row: 3, offset: 2 }
        );
        assert!(plan.deferred_execution_notes.is_empty());
    }

    #[test]
    fn executes_cursor_relative_offset_when_target_execution_is_enabled() {
        let frame = compose_text_scene(&TextFrameSpec {
            text: "cursor".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Cursor,
                offset: 2,
                width_mode: WidthMode::Full,
                height_mode: HeightMode::Auto,
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::None,
                restore_policy: RestorePolicy::LeaveCursorAtBottom,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
            }),
            overflow_applications: Vec::new(),
        })
        .frames
        .remove(0);

        let plan = plan_frame_for_target_execution(&frame, true);

        assert_eq!(plan.output, "\u{1b}[2Bcursor");
        assert_eq!(
            plan.cursor_action,
            RuntimeCursorAction::ExecutedRelative { offset: 2 }
        );
    }

    #[test]
    fn executes_clear_screen_only_when_target_execution_is_enabled() {
        let scene = compose_text_scene(&TextFrameSpec {
            text: "boom".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Cursor,
                offset: 0,
                width_mode: WidthMode::Full,
                height_mode: HeightMode::Auto,
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::ClearScreen,
                restore_policy: RestorePolicy::LeaveCursorAtBottom,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
            }),
            overflow_applications: Vec::new(),
        });

        let non_executing = plan_scene_once(&scene);
        let executing = plan_scene_for_target_execution(&scene, true);

        assert_eq!(non_executing.output, "boom");
        assert_eq!(executing.output_preview, "boom");
        assert_eq!(executing.output, "\u{1b}[2J\u{1b}[Hboom");
        assert_eq!(
            executing.frames[0].clear_action,
            RuntimeClearAction::ExecutedClearScreen
        );
        assert_eq!(execute_scene_once(&scene), "\u{1b}[2J\u{1b}[Hboom");
    }

    #[test]
    fn executes_simple_clear_rect_only_for_safe_supported_cases() {
        let frame = compose_text_scene(&TextFrameSpec {
            text: "line1\nline2".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Cursor,
                offset: 0,
                width_mode: WidthMode::Full,
                height_mode: HeightMode::Lines(2),
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::ClearRect,
                restore_policy: RestorePolicy::LeaveCursorAtBottom,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
            }),
            overflow_applications: Vec::new(),
        })
        .frames
        .remove(0);

        let plan = plan_frame_for_target_execution(&frame, true);

        assert_eq!(
            plan.clear_action,
            RuntimeClearAction::ExecutedClearRect { lines: 2 }
        );
        assert_eq!(
            plan.output,
            "\u{1b}[2K\u{1b}[1B\r\u{1b}[2K\u{1b}[1A\rline1\nline2"
        );
    }

    #[test]
    fn unsupported_placement_remains_deferred_under_target_execution() {
        let frame = compose_text_scene(&TextFrameSpec {
            text: "defer".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Prompt,
                offset: 1,
                width_mode: WidthMode::Columns(8),
                height_mode: HeightMode::Lines(1),
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::None,
                restore_policy: RestorePolicy::RestoreCursor,
                restore_mode: RestoreMode::AttemptBufferCapture,
            }),
            overflow_applications: Vec::new(),
        })
        .frames
        .remove(0);

        let plan = plan_frame_for_target_execution(&frame, true);

        assert_eq!(plan.output, "defer");
        assert_eq!(
            plan.cursor_action,
            RuntimeCursorAction::Deferred {
                reason: "prompt anchor placement requires prompt tracking and is not executed yet"
                    .to_string(),
            }
        );
        assert!(
            plan.deferred_execution_notes
                .iter()
                .any(|note| { note.contains("prompt anchor placement requires prompt tracking") })
        );
    }

    #[test]
    fn unsupported_clear_policies_remain_deferred_under_target_execution() {
        let frame = compose_text_scene(&TextFrameSpec {
            text: "defer".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Cursor,
                offset: 0,
                width_mode: WidthMode::Full,
                height_mode: HeightMode::Auto,
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::ClearAbovePrompt(2),
                restore_policy: RestorePolicy::RestoreCursor,
                restore_mode: RestoreMode::AttemptBufferCapture,
            }),
            overflow_applications: Vec::new(),
        })
        .frames
        .remove(0);

        let plan = plan_frame_for_target_execution(&frame, true);

        assert_eq!(plan.output, "defer");
        assert_eq!(plan.output_preview, "defer");
        assert_eq!(
            plan.clear_action,
            RuntimeClearAction::Deferred(ClearPolicy::ClearAbovePrompt(2))
        );
        assert_eq!(
            plan.restore_action,
            RuntimeRestoreAction::Deferred(RuntimeRestoreRequest {
                policy: RestorePolicy::RestoreCursor,
                mode: RestoreMode::AttemptBufferCapture,
            })
        );
        assert!(
            plan.deferred_execution_notes
                .iter()
                .any(|note| note.contains("clear policy `ClearAbovePrompt(2)` is deferred"))
        );
    }

    #[test]
    fn unsupported_clear_rect_remains_deferred_when_area_is_not_full_width() {
        let frame = compose_text_scene(&TextFrameSpec {
            text: "narrow".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Cursor,
                offset: 0,
                width_mode: WidthMode::Columns(6),
                height_mode: HeightMode::Lines(1),
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::ClearRect,
                restore_policy: RestorePolicy::LeaveCursorAtBottom,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
            }),
            overflow_applications: Vec::new(),
        })
        .frames
        .remove(0);

        let plan = plan_frame_for_target_execution(&frame, true);

        assert_eq!(
            plan.clear_action,
            RuntimeClearAction::Deferred(ClearPolicy::ClearRect)
        );
        assert_eq!(plan.output, "narrow");
    }

    #[test]
    fn animation_config_caps_requested_fps_to_settings_max() {
        let config = plan_animation_config(
            30,
            Some(60),
            12,
            true,
            "",
            false,
            false,
            false,
            false,
            false,
            false,
        );

        assert_eq!(config.frame_count, 30);
        assert_eq!(config.requested_fps, Some(60));
        assert_eq!(config.effective_fps, 12);
        assert!(config.fps_capped_by_settings_max);
        assert_eq!(config.frame_separator, "");
        assert!(!config.clear_each_frame);
        assert!(!config.clear_each_frame_effective);
        assert!(!config.preview_requested);
        assert!(!config.loop_requested);
        assert!(!config.loop_effective);
        assert!(!config.preview_controls_enabled);
        assert!(!config.raw_mode_required);
        assert!(!config.stop_on_key_enabled);
        assert!(!config.hide_cursor);
        assert!(config.execute_target);
    }

    #[test]
    fn animation_config_marks_preview_as_raw_mode_stop_on_key() {
        let config = plan_animation_config(
            4,
            Some(24),
            30,
            true,
            "",
            false,
            true,
            true,
            false,
            false,
            false,
        );

        assert_eq!(config.frame_count, 4);
        assert!(config.preview_requested);
        assert!(config.loop_requested);
        assert!(config.loop_effective);
        assert!(!config.preview_controls_enabled);
        assert!(config.raw_mode_required);
        assert!(config.stop_on_key_enabled);
    }

    #[test]
    fn animation_config_disables_loop_without_preview() {
        let config = plan_animation_config(
            4,
            Some(24),
            30,
            true,
            "",
            false,
            false,
            true,
            false,
            false,
            false,
        );

        assert!(!config.preview_requested);
        assert!(config.loop_requested);
        assert!(!config.loop_effective);
    }

    #[test]
    fn animation_config_enables_preview_controls_only_with_preview() {
        let with_preview = plan_animation_config(
            4,
            Some(24),
            30,
            true,
            "",
            false,
            true,
            false,
            true,
            false,
            false,
        );
        let without_preview = plan_animation_config(
            4,
            Some(24),
            30,
            true,
            "",
            false,
            false,
            false,
            true,
            false,
            false,
        );

        assert!(with_preview.preview_controls_enabled);
        assert!(!without_preview.preview_controls_enabled);
    }

    #[test]
    fn animation_output_reuses_one_frame_execution_per_scene() {
        let scene = compose_text_scene(&TextFrameSpec {
            text: "frame".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget {
                anchor: Anchor::Cursor,
                offset: 0,
                width_mode: WidthMode::Full,
                height_mode: HeightMode::Auto,
                clip_policy: pal_core::ClipPolicy::Clip,
                clear_policy: ClearPolicy::ClearScreen,
                restore_policy: RestorePolicy::LeaveCursorAtBottom,
                restore_mode: RestoreMode::RestoreLastPalDrawn,
            }),
            overflow_applications: Vec::new(),
        });
        let scenes = vec![scene.clone(), scene];
        let config = plan_animation_config(
            2,
            Some(30),
            30,
            true,
            "",
            false,
            false,
            false,
            false,
            false,
            false,
        );

        let output = execute_scene_frames(&scenes, &config);

        assert_eq!(output.config.effective_fps, 30);
        assert_eq!(output.frame_outputs.len(), 2);
        assert_eq!(output.forced_clear_screen_frames, vec![false, false]);
        assert_eq!(output.frame_outputs[0], "\u{1b}[2J\u{1b}[Hframe");
        assert_eq!(output.frame_outputs[1], "\u{1b}[2J\u{1b}[Hframe");
        assert_eq!(
            output.output,
            "\u{1b}[2J\u{1b}[Hframe\u{1b}[2J\u{1b}[Hframe"
        );
    }

    #[test]
    fn animation_output_wraps_cursor_hide_show_when_enabled() {
        let scene = compose_text_scene(&TextFrameSpec {
            text: "frame".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget::default()),
            overflow_applications: Vec::new(),
        });
        let config = plan_animation_config(
            1,
            Some(30),
            30,
            false,
            "\n",
            false,
            false,
            false,
            false,
            true,
            false,
        );
        let output = execute_scene_frames(&[scene], &config);
        assert!(output.output.starts_with("\u{1b}[?25l"));
        assert!(output.output.ends_with("\u{1b}[?25h"));
    }

    #[test]
    fn write_scene_frames_internal_restores_cursor_on_wait_error() {
        let scene = compose_text_scene(&TextFrameSpec {
            text: "frame".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget::default()),
            overflow_applications: Vec::new(),
        });
        let scenes = vec![scene.clone(), scene];
        let config = plan_animation_config(
            2,
            Some(30),
            30,
            false,
            "\n",
            false,
            false,
            false,
            false,
            true,
            false,
        );
        let mut buffer = Vec::new();
        let error = write_scene_frames_internal(&scenes, &config, &mut buffer, false, |_delay| {
            Err(io::Error::other("wait failure"))
        })
        .expect_err("wait hook error should bubble");
        assert!(error.to_string().contains("wait failure"));
        let output = String::from_utf8(buffer).expect("utf8 output");
        assert!(output.starts_with("\u{1b}[?25l"));
        assert!(output.ends_with("\u{1b}[?25h"));
    }

    #[test]
    fn preview_loop_stops_early_when_wait_hook_requests_stop() {
        let scene = compose_text_scene(&TextFrameSpec {
            text: "frame".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget::default()),
            overflow_applications: Vec::new(),
        });
        let scenes = vec![scene.clone(), scene.clone(), scene];
        let config = plan_animation_config(
            3,
            Some(30),
            30,
            false,
            "\n",
            false,
            true,
            false,
            false,
            false,
            false,
        );
        let mut output = Vec::new();
        let mut wait_calls = 0usize;

        let report =
            write_scene_frames_internal(&scenes, &config, &mut output, false, |_frame_delay| {
                wait_calls += 1;
                if wait_calls == 1 {
                    Ok(WaitDecision::Stop)
                } else {
                    Ok(WaitDecision::Continue)
                }
            })
            .expect("preview loop succeeds");

        assert_eq!(String::from_utf8(output).expect("utf8"), "frame");
        assert_eq!(report.frames_written, 1);
        assert!(report.stopped_on_key);
        assert_eq!(wait_calls, 1);
    }

    #[test]
    fn animation_output_applies_separator_without_target_execution() {
        let scene = compose_text_scene(&TextFrameSpec {
            text: "frame".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget::default()),
            overflow_applications: Vec::new(),
        });
        let config = plan_animation_config(
            2,
            Some(30),
            30,
            false,
            "\n",
            true,
            false,
            false,
            false,
            false,
            false,
        );

        let output = execute_scene_frames(&[scene.clone(), scene], &config);

        assert_eq!(output.output, "frame\nframe");
        assert_eq!(output.forced_clear_screen_frames, vec![false, false]);
        assert!(!output.config.clear_each_frame_effective);
    }

    #[test]
    fn animation_output_forces_clear_screen_per_frame_only_when_enabled_for_target_execution() {
        let scene = compose_text_scene(&TextFrameSpec {
            text: "frame".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget::default()),
            overflow_applications: Vec::new(),
        });
        let config = plan_animation_config(
            2,
            Some(30),
            30,
            true,
            "",
            true,
            false,
            false,
            false,
            false,
            false,
        );

        let output = execute_scene_frames(&[scene.clone(), scene], &config);

        assert_eq!(output.forced_clear_screen_frames, vec![true, true]);
        assert_eq!(output.frame_outputs[0], "\u{1b}[2J\u{1b}[Hframe");
        assert_eq!(output.frame_outputs[1], "\u{1b}[2J\u{1b}[Hframe");
    }

    #[test]
    fn preview_loop_mode_repeats_frames_until_wait_hook_stops() {
        let scene_a = compose_text_scene(&TextFrameSpec {
            text: "a".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget::default()),
            overflow_applications: Vec::new(),
        });
        let scene_b = compose_text_scene(&TextFrameSpec {
            text: "b".to_string(),
            fg_sequence: None,
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
            placement: RenderPlacement::from(&pal_core::RenderTarget::default()),
            overflow_applications: Vec::new(),
        });
        let scenes = vec![scene_a, scene_b];
        let config = plan_animation_config(
            2,
            Some(30),
            30,
            false,
            "\n",
            false,
            true,
            true,
            false,
            false,
            false,
        );
        let mut output = Vec::new();
        let mut wait_calls = 0usize;

        let report =
            write_scene_frames_internal(&scenes, &config, &mut output, true, |_frame_delay| {
                wait_calls += 1;
                if wait_calls == 3 {
                    Ok(WaitDecision::Stop)
                } else {
                    Ok(WaitDecision::Continue)
                }
            })
            .expect("preview loop succeeds");

        assert_eq!(String::from_utf8(output).expect("utf8"), "a\nb\na");
        assert_eq!(report.frames_written, 3);
        assert!(report.stopped_on_key);
    }

    #[test]
    fn preview_control_decision_quit_and_pause_keys_are_supported() {
        let mut paused = false;

        let pause = preview_control_decision(
            Event::Key(crossterm::event::KeyEvent::new(
                KeyCode::Char(' '),
                KeyModifiers::NONE,
            )),
            &mut paused,
        );
        assert_eq!(pause, PreviewControlDecision::StayPaused);
        assert!(paused);

        let still_paused = preview_control_decision(
            Event::Key(crossterm::event::KeyEvent::new(
                KeyCode::Char('x'),
                KeyModifiers::NONE,
            )),
            &mut paused,
        );
        assert_eq!(still_paused, PreviewControlDecision::StayPaused);
        assert!(paused);

        let resume = preview_control_decision(
            Event::Key(crossterm::event::KeyEvent::new(
                KeyCode::Char(' '),
                KeyModifiers::NONE,
            )),
            &mut paused,
        );
        assert_eq!(resume, PreviewControlDecision::Continue);
        assert!(!paused);

        let quit = preview_control_decision(
            Event::Key(crossterm::event::KeyEvent::new(
                KeyCode::Char('q'),
                KeyModifiers::NONE,
            )),
            &mut paused,
        );
        assert_eq!(quit, PreviewControlDecision::Stop);
    }

    #[test]
    fn preview_control_decision_stops_on_ctrl_c_and_esc() {
        let mut paused = false;
        let ctrl_c = preview_control_decision(
            Event::Key(crossterm::event::KeyEvent::new(
                KeyCode::Char('c'),
                KeyModifiers::CONTROL,
            )),
            &mut paused,
        );
        assert_eq!(ctrl_c, PreviewControlDecision::Stop);

        let esc = preview_control_decision(
            Event::Key(crossterm::event::KeyEvent::new(
                KeyCode::Esc,
                KeyModifiers::NONE,
            )),
            &mut paused,
        );
        assert_eq!(esc, PreviewControlDecision::Stop);
    }

    #[test]
    fn preview_control_decision_maps_r_to_randomize() {
        let mut paused = false;
        let randomize = preview_control_decision(
            Event::Key(crossterm::event::KeyEvent::new(
                KeyCode::Char('r'),
                KeyModifiers::NONE,
            )),
            &mut paused,
        );
        assert_eq!(randomize, PreviewControlDecision::Randomize);
    }
}
