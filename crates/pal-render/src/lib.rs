use pal_core::{
    Anchor, CapabilityTierName, ClearPolicy, ClipPolicy, ColorOrClear, HeightMode,
    MaterializedDocument, OverflowMode, RenderTarget, RestoreMode, RestorePolicy, RunSpec,
    ScopeOverflowApplication, WidthMode,
};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RenderBuffer {
    chunks: Vec<String>,
}

impl RenderBuffer {
    pub fn push_str(&mut self, value: impl Into<String>) {
        self.chunks.push(value.into());
    }

    pub fn push_line(&mut self, value: impl AsRef<str>) {
        self.chunks.push(value.as_ref().to_string());
        self.chunks.push("\n".to_string());
    }

    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    pub fn into_frame(self) -> String {
        self.chunks.concat()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticRenderSpec {
    pub text: String,
    pub fg_sequence: Option<Vec<ColorOrClear>>,
    pub bg_sequence: Option<Vec<ColorOrClear>>,
    pub tier: CapabilityTierName,
    pub cycle_sequences: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFrameSpec {
    pub text: String,
    pub fg_sequence: Option<Vec<ColorOrClear>>,
    pub bg_sequence: Option<Vec<ColorOrClear>>,
    pub tier: CapabilityTierName,
    pub cycle_sequences: bool,
    pub placement: RenderPlacement,
    pub overflow_applications: Vec<ScopeOverflowApplication>,
}

impl From<&StaticRenderSpec> for TextFrameSpec {
    fn from(spec: &StaticRenderSpec) -> Self {
        Self {
            text: spec.text.clone(),
            fg_sequence: spec.fg_sequence.clone(),
            bg_sequence: spec.bg_sequence.clone(),
            tier: spec.tier,
            cycle_sequences: spec.cycle_sequences,
            placement: RenderPlacement::from(&RenderTarget::default()),
            overflow_applications: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderStyle {
    pub fg: Option<ColorOrClear>,
    pub bg: Option<ColorOrClear>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSegment {
    pub text: String,
    pub style: RenderStyle,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderLine {
    pub segments: Vec<RenderSegment>,
}

impl RenderLine {
    pub fn plain_text(&self) -> String {
        self.segments
            .iter()
            .map(|segment| segment.text.as_str())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderArea {
    pub anchor: Anchor,
    pub offset: i32,
    pub width_mode: WidthMode,
    pub height_mode: HeightMode,
    pub clip_policy: ClipPolicy,
}

impl From<&RenderTarget> for RenderArea {
    fn from(target: &RenderTarget) -> Self {
        Self {
            anchor: target.anchor.clone(),
            offset: target.offset,
            width_mode: target.width_mode.clone(),
            height_mode: target.height_mode.clone(),
            clip_policy: target.clip_policy.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClearPlan {
    None,
    Deferred(ClearPolicy),
}

impl ClearPlan {
    pub fn from_clear_policy(policy: ClearPolicy) -> Self {
        match policy {
            ClearPolicy::None => Self::None,
            other => Self::Deferred(other),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestorePlan {
    None,
    Deferred {
        policy: RestorePolicy,
        mode: RestoreMode,
    },
}

impl RestorePlan {
    pub fn from_policy_and_mode(policy: RestorePolicy, mode: RestoreMode) -> Self {
        match (&policy, &mode) {
            (RestorePolicy::LeaveCursorAtBottom, RestoreMode::None) => Self::None,
            _ => Self::Deferred { policy, mode },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderPlacement {
    pub area: RenderArea,
    pub clear_plan: ClearPlan,
    pub restore_plan: RestorePlan,
}

impl RenderPlacement {
    pub fn from_run_spec(run_spec: &RunSpec) -> Self {
        Self {
            area: RenderArea::from(&run_spec.render_target),
            clear_plan: ClearPlan::from_clear_policy(run_spec.clear_policy.clone()),
            restore_plan: RestorePlan::from_policy_and_mode(
                run_spec.render_target.restore_policy.clone(),
                run_spec.restore_mode.clone(),
            ),
        }
    }
}

impl From<&RenderTarget> for RenderPlacement {
    fn from(target: &RenderTarget) -> Self {
        Self {
            area: RenderArea::from(target),
            clear_plan: ClearPlan::from_clear_policy(target.clear_policy.clone()),
            restore_plan: RestorePlan::from_policy_and_mode(
                target.restore_policy.clone(),
                target.restore_mode.clone(),
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderFrame {
    pub tier: CapabilityTierName,
    pub placement: RenderPlacement,
    pub lines: Vec<RenderLine>,
    pub overflow_mode: Option<OverflowMode>,
    pub overflow_applications: Vec<ScopeOverflowApplication>,
}

impl RenderFrame {
    pub fn plain_text(&self) -> String {
        lines_to_plain_text(&self.lines)
    }

    fn with_overflow_mode(mut self, overflow_mode: OverflowMode) -> Self {
        self.overflow_mode = Some(overflow_mode);
        self
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RenderScene {
    pub frames: Vec<RenderFrame>,
}

pub fn compose_static_frame(spec: &StaticRenderSpec) -> RenderFrame {
    compose_text_frame(&TextFrameSpec::from(spec))
}

pub fn compose_text_scene(spec: &TextFrameSpec) -> RenderScene {
    RenderScene {
        frames: vec![compose_text_frame(spec)],
    }
}

pub fn compose_text_frame(spec: &TextFrameSpec) -> RenderFrame {
    let mut lines = vec![RenderLine::default()];
    let mut current_style: Option<RenderStyle> = None;
    let mut current_text = String::new();

    for (index, ch) in spec.text.chars().enumerate() {
        if ch == '\n' {
            flush_segment(
                lines.last_mut().expect("line exists"),
                &mut current_style,
                &mut current_text,
            );
            lines.push(RenderLine::default());
            continue;
        }

        let next_style = style_at(spec, index);
        match current_style.as_ref() {
            Some(active_style) if active_style == &next_style => current_text.push(ch),
            _ => {
                flush_segment(
                    lines.last_mut().expect("line exists"),
                    &mut current_style,
                    &mut current_text,
                );
                current_style = Some(next_style);
                current_text.push(ch);
            }
        }
    }

    flush_segment(
        lines.last_mut().expect("line exists"),
        &mut current_style,
        &mut current_text,
    );

    RenderFrame {
        tier: spec.tier,
        placement: spec.placement.clone(),
        lines,
        overflow_mode: None,
        overflow_applications: spec.overflow_applications.clone(),
    }
}

pub fn render_static_text(spec: &StaticRenderSpec) -> String {
    render_frame_to_ansi(&compose_static_frame(spec))
}

pub fn compose_materialized_frame(
    document: &MaterializedDocument,
    placement: RenderPlacement,
    tier: CapabilityTierName,
    fg_sequence: Option<Vec<ColorOrClear>>,
    bg_sequence: Option<Vec<ColorOrClear>>,
    cycle_sequences: bool,
) -> RenderFrame {
    compose_text_frame(&TextFrameSpec {
        text: document.output_lines.join("\n"),
        fg_sequence,
        bg_sequence,
        tier,
        cycle_sequences,
        placement,
        overflow_applications: document.overflow_applications.clone(),
    })
    .with_overflow_mode(document.overflow_mode.clone())
}

pub fn compose_materialized_scene(
    document: &MaterializedDocument,
    placement: RenderPlacement,
    tier: CapabilityTierName,
    fg_sequence: Option<Vec<ColorOrClear>>,
    bg_sequence: Option<Vec<ColorOrClear>>,
    cycle_sequences: bool,
) -> RenderScene {
    RenderScene {
        frames: vec![compose_materialized_frame(
            document,
            placement,
            tier,
            fg_sequence,
            bg_sequence,
            cycle_sequences,
        )],
    }
}

pub fn render_scene_to_ansi(scene: &RenderScene) -> String {
    let mut buffer = RenderBuffer::default();
    for frame in &scene.frames {
        buffer.push_str(render_frame_to_ansi(frame));
    }
    buffer.into_frame()
}

pub fn render_frame_to_ansi(frame: &RenderFrame) -> String {
    let mut buffer = RenderBuffer::default();
    let mut active_style = RenderStyle::default();
    let mut wrote_style = false;

    for (line_index, line) in frame.lines.iter().enumerate() {
        for segment in &line.segments {
            write_style_transition(&mut buffer, &active_style, &segment.style, &mut wrote_style);
            active_style = segment.style.clone();
            buffer.push_str(&segment.text);
        }

        if line_index + 1 < frame.lines.len() {
            buffer.push_str("\n");
        }
    }

    if wrote_style && !frame.plain_text().is_empty() {
        buffer.push_str("\u{1b}[0m");
    }

    buffer.into_frame()
}

fn flush_segment(
    line: &mut RenderLine,
    current_style: &mut Option<RenderStyle>,
    current_text: &mut String,
) {
    if current_text.is_empty() {
        return;
    }

    line.segments.push(RenderSegment {
        text: std::mem::take(current_text),
        style: current_style.take().unwrap_or_default(),
    });
}

fn lines_to_plain_text(lines: &[RenderLine]) -> String {
    let mut output = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            output.push('\n');
        }
        output.push_str(&line.plain_text());
    }
    output
}

fn style_at(spec: &TextFrameSpec, index: usize) -> RenderStyle {
    if spec.tier == CapabilityTierName::Plain {
        return RenderStyle::default();
    }

    RenderStyle {
        fg: sequence_color_at(spec.fg_sequence.as_deref(), index, spec.cycle_sequences).cloned(),
        bg: sequence_color_at(spec.bg_sequence.as_deref(), index, spec.cycle_sequences).cloned(),
    }
}

fn write_style_transition(
    buffer: &mut RenderBuffer,
    active_style: &RenderStyle,
    next_style: &RenderStyle,
    wrote_style: &mut bool,
) {
    if active_style.fg != next_style.fg {
        match &next_style.fg {
            Some(color) => {
                buffer.push_str(color_to_ansi(color, true));
                *wrote_style = true;
            }
            None if active_style.fg.is_some() => {
                buffer.push_str("\u{1b}[39m");
                *wrote_style = true;
            }
            None => {}
        }
    }

    if active_style.bg != next_style.bg {
        match &next_style.bg {
            Some(color) => {
                buffer.push_str(color_to_ansi(color, false));
                *wrote_style = true;
            }
            None if active_style.bg.is_some() => {
                buffer.push_str("\u{1b}[49m");
                *wrote_style = true;
            }
            None => {}
        }
    }
}

fn sequence_color_at<'a>(
    sequence: Option<&'a [ColorOrClear]>,
    index: usize,
    cycle: bool,
) -> Option<&'a ColorOrClear> {
    let sequence = sequence?;
    if sequence.is_empty() {
        return None;
    }

    if cycle {
        sequence.get(index % sequence.len())
    } else {
        let last_index = sequence.len() - 1;
        sequence.get(index.min(last_index))
    }
}

fn color_to_ansi(color: &ColorOrClear, foreground: bool) -> String {
    match color {
        ColorOrClear::Rgb(red, green, blue) => {
            let selector = if foreground { 38 } else { 48 };
            format!("\u{1b}[{selector};2;{red};{green};{blue}m")
        }
        ColorOrClear::Ansi256(code) => {
            let selector = if foreground { 38 } else { 48 };
            format!("\u{1b}[{selector};5;{code}m")
        }
        ColorOrClear::Ansi16(code) => {
            let base = if foreground { 30 } else { 40 };
            let bright_base = if foreground { 90 } else { 100 };
            let value = usize::from(*code);
            if value < 8 {
                format!("\u{1b}[{}m", base + value)
            } else {
                format!("\u{1b}[{}m", bright_base + (value - 8))
            }
        }
        ColorOrClear::Clear => {
            if foreground {
                "\u{1b}[39m".to_string()
            } else {
                "\u{1b}[49m".to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use pal_core::{
        Anchor, CapabilityTierName, ClearPolicy, ClipPolicy, ColorOrClear, FillLineTarget,
        HandoffNeighborResolution, HeightMode, MaterializationDiagnostic, MaterializedDocument,
        OverflowFragment, OverflowFragmentKind, OverflowMode, PlaceholderOverflowApplication,
        RenderTarget, RestoreMode, RestorePolicy, RunSpec, ScopeOverflowApplication, Span,
        WidthMode,
    };

    use super::{
        ClearPlan, RenderArea, RenderBuffer, RenderLine, RenderPlacement, RenderSegment,
        RenderStyle, RestorePlan, StaticRenderSpec, TextFrameSpec, compose_materialized_frame,
        compose_materialized_scene, compose_static_frame, compose_text_scene, render_frame_to_ansi,
        render_scene_to_ansi, render_static_text,
    };

    fn sample_span() -> Span {
        Span {
            start: 0,
            end: 0,
            start_line: 0,
            end_line: 0,
        }
    }

    fn materialized_document(
        output_lines: Vec<&str>,
        overflow_mode: OverflowMode,
        overflow_applications: Vec<ScopeOverflowApplication>,
    ) -> MaterializedDocument {
        MaterializedDocument {
            expanded_source: output_lines.join("\n"),
            original_lines: output_lines
                .iter()
                .map(|line| (*line).to_string())
                .collect(),
            output_lines: output_lines
                .iter()
                .map(|line| (*line).to_string())
                .collect(),
            operations: Vec::new(),
            scope_outputs: Vec::new(),
            overflow_applications,
            diagnostics: Vec::<MaterializationDiagnostic>::new(),
            overflow_mode,
        }
    }

    #[test]
    fn collects_output_into_single_frame() {
        let mut buffer = RenderBuffer::default();
        buffer.push_str("pal");
        buffer.push_line(" color");
        buffer.push_str("render");

        assert_eq!(buffer.into_frame(), "pal color\nrender");
    }

    #[test]
    fn frame_contains_line_and_segment_metadata() {
        let frame = compose_static_frame(&StaticRenderSpec {
            text: "ab\nc".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3), ColorOrClear::Rgb(4, 5, 6)]),
            bg_sequence: Some(vec![ColorOrClear::Rgb(7, 8, 9)]),
            tier: CapabilityTierName::Full,
            cycle_sequences: false,
        });

        assert_eq!(
            frame.placement,
            RenderPlacement::from(&RenderTarget::default())
        );
        assert_eq!(frame.lines.len(), 2);
        assert_eq!(
            frame.lines[0],
            RenderLine {
                segments: vec![
                    RenderSegment {
                        text: "a".to_string(),
                        style: RenderStyle {
                            fg: Some(ColorOrClear::Rgb(1, 2, 3)),
                            bg: Some(ColorOrClear::Rgb(7, 8, 9)),
                        },
                    },
                    RenderSegment {
                        text: "b".to_string(),
                        style: RenderStyle {
                            fg: Some(ColorOrClear::Rgb(4, 5, 6)),
                            bg: Some(ColorOrClear::Rgb(7, 8, 9)),
                        },
                    },
                ],
            }
        );
        assert_eq!(
            frame.lines[1],
            RenderLine {
                segments: vec![RenderSegment {
                    text: "c".to_string(),
                    style: RenderStyle {
                        fg: Some(ColorOrClear::Rgb(4, 5, 6)),
                        bg: Some(ColorOrClear::Rgb(7, 8, 9)),
                    },
                }],
            }
        );
    }

    #[test]
    fn plain_tier_fallback_still_emits_plain_text() {
        let frame = compose_static_frame(&StaticRenderSpec {
            text: "plain\ntext".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3)]),
            bg_sequence: Some(vec![ColorOrClear::Rgb(4, 5, 6)]),
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
        });

        assert_eq!(render_frame_to_ansi(&frame), "plain\ntext");
        assert_eq!(frame.plain_text(), "plain\ntext");
    }

    #[test]
    fn render_placement_can_bridge_run_spec_metadata() {
        let run_spec = RunSpec {
            animation_style: None,
            duration_ms: Some(100),
            duration_mode: pal_core::DurationMode::Fixed,
            interrupt_policy: pal_core::InterruptPolicy::None,
            render_target: RenderTarget {
                anchor: Anchor::Top,
                offset: 2,
                width_mode: WidthMode::Columns(40),
                height_mode: HeightMode::Lines(3),
                clip_policy: ClipPolicy::Overflow,
                clear_policy: ClearPolicy::ClearScreen,
                restore_policy: RestorePolicy::RestoreCursor,
                restore_mode: RestoreMode::AttemptBufferCapture,
            },
            clear_policy: ClearPolicy::ClearRect,
            restore_mode: RestoreMode::None,
            next: None,
            wait_key: None,
            prompt_placement: pal_core::PromptPlacement::NewLine,
        };

        assert_eq!(
            RenderPlacement::from_run_spec(&run_spec),
            RenderPlacement {
                area: RenderArea {
                    anchor: Anchor::Top,
                    offset: 2,
                    width_mode: WidthMode::Columns(40),
                    height_mode: HeightMode::Lines(3),
                    clip_policy: ClipPolicy::Overflow,
                },
                clear_plan: ClearPlan::Deferred(ClearPolicy::ClearRect),
                restore_plan: RestorePlan::Deferred {
                    policy: RestorePolicy::RestoreCursor,
                    mode: RestoreMode::None,
                },
            }
        );
    }

    #[test]
    fn scene_wraps_single_composed_frame() {
        let spec = TextFrameSpec::from(&StaticRenderSpec {
            text: "scene".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3)]),
            bg_sequence: None,
            tier: CapabilityTierName::Static,
            cycle_sequences: true,
        });

        let scene = compose_text_scene(&spec);

        assert_eq!(scene.frames.len(), 1);
        assert_eq!(
            render_scene_to_ansi(&scene),
            render_static_text(&StaticRenderSpec {
                text: "scene".to_string(),
                fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3)]),
                bg_sequence: None,
                tier: CapabilityTierName::Static,
                cycle_sequences: true,
            })
        );
    }

    #[test]
    fn materialized_clip_preview_output_is_preserved() {
        let document = materialized_document(vec!["head", "body"], OverflowMode::Wrap, Vec::new());
        let frame = compose_materialized_frame(
            &document,
            RenderPlacement::from(&RenderTarget::default()),
            CapabilityTierName::Full,
            Some(vec![ColorOrClear::Rgb(1, 2, 3)]),
            None,
            true,
        );

        assert_eq!(frame.plain_text(), "head\nbody");
        assert_eq!(
            render_frame_to_ansi(&frame),
            "\u{1b}[38;2;1;2;3mhead\nbody\u{1b}[0m"
        );
    }

    #[test]
    fn materialized_overflow_metadata_is_preserved_in_scene_frame() {
        let overflow_applications = vec![
            ScopeOverflowApplication {
                scope_id: 1,
                target_range: sample_span(),
                placeholders: vec![PlaceholderOverflowApplication::Wrap(
                    pal_core::WrapOverflowApplication {
                        placeholder_key: "body".to_string(),
                        queue: vec![OverflowFragment {
                            kind: OverflowFragmentKind::WidthRemainder,
                            source_line_index: 0,
                            source_column: 4,
                            value: "tail".to_string(),
                        }],
                    },
                )],
            },
            ScopeOverflowApplication {
                scope_id: 2,
                target_range: sample_span(),
                placeholders: vec![PlaceholderOverflowApplication::Fill(
                    pal_core::FillOverflowApplication {
                        placeholder_key: "fill".to_string(),
                        source_lines: vec!["ab".to_string()],
                        targets: vec![FillLineTarget {
                            target_line_index: 0,
                            target_width: 4,
                        }],
                    },
                )],
            },
            ScopeOverflowApplication {
                scope_id: 3,
                target_range: sample_span(),
                placeholders: vec![PlaceholderOverflowApplication::Handoff(
                    pal_core::HandoffOverflowApplication {
                        placeholder_key: "next".to_string(),
                        pending: vec![OverflowFragment {
                            kind: OverflowFragmentKind::ExtraLine,
                            source_line_index: 1,
                            source_column: 0,
                            value: "carry".to_string(),
                        }],
                        neighbor_resolution: HandoffNeighborResolution::Deferred,
                    },
                )],
            },
        ];
        let document = materialized_document(
            vec!["preview"],
            OverflowMode::Handoff,
            overflow_applications.clone(),
        );

        let scene = compose_materialized_scene(
            &document,
            RenderPlacement::from(&RenderTarget::default()),
            CapabilityTierName::Plain,
            None,
            None,
            true,
        );

        assert_eq!(scene.frames.len(), 1);
        assert_eq!(scene.frames[0].overflow_mode, Some(OverflowMode::Handoff));
        assert_eq!(scene.frames[0].overflow_applications, overflow_applications);
        assert_eq!(render_scene_to_ansi(&scene), "preview");
    }

    #[test]
    fn empty_materialized_document_composes_cleanly() {
        let document = materialized_document(vec![""], OverflowMode::Clip, Vec::new());
        let frame = compose_materialized_frame(
            &document,
            RenderPlacement::from(&RenderTarget::default()),
            CapabilityTierName::Plain,
            None,
            None,
            true,
        );

        assert_eq!(frame.plain_text(), "");
        assert_eq!(frame.overflow_mode, Some(OverflowMode::Clip));
        assert!(frame.overflow_applications.is_empty());
        assert_eq!(render_frame_to_ansi(&frame), "");
    }

    #[test]
    fn renders_plain_text_without_color() {
        let rendered = render_static_text(&StaticRenderSpec {
            text: "plain".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3)]),
            bg_sequence: None,
            tier: CapabilityTierName::Plain,
            cycle_sequences: true,
        });

        assert_eq!(rendered, "plain");
    }

    #[test]
    fn fg_sequence_cycles() {
        let rendered = render_static_text(&StaticRenderSpec {
            text: "abc".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3), ColorOrClear::Rgb(4, 5, 6)]),
            bg_sequence: None,
            tier: CapabilityTierName::Full,
            cycle_sequences: true,
        });

        assert_eq!(
            rendered,
            "\u{1b}[38;2;1;2;3ma\u{1b}[38;2;4;5;6mb\u{1b}[38;2;1;2;3mc\u{1b}[0m"
        );
    }

    #[test]
    fn bg_sequence_cycles_independently() {
        let rendered = render_static_text(&StaticRenderSpec {
            text: "abc".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3)]),
            bg_sequence: Some(vec![ColorOrClear::Rgb(4, 5, 6), ColorOrClear::Rgb(7, 8, 9)]),
            tier: CapabilityTierName::Safe,
            cycle_sequences: true,
        });

        assert_eq!(
            rendered,
            "\u{1b}[38;2;1;2;3m\u{1b}[48;2;4;5;6ma\u{1b}[48;2;7;8;9mb\u{1b}[48;2;4;5;6mc\u{1b}[0m"
        );
    }

    #[test]
    fn fg_and_bg_sequences_can_have_different_lengths() {
        let rendered = render_static_text(&StaticRenderSpec {
            text: "abcd".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3), ColorOrClear::Rgb(4, 5, 6)]),
            bg_sequence: Some(vec![ColorOrClear::Rgb(7, 8, 9)]),
            tier: CapabilityTierName::Static,
            cycle_sequences: true,
        });

        assert_eq!(
            rendered,
            "\u{1b}[38;2;1;2;3m\u{1b}[48;2;7;8;9ma\u{1b}[38;2;4;5;6mb\u{1b}[38;2;1;2;3mc\u{1b}[38;2;4;5;6md\u{1b}[0m"
        );
    }

    #[test]
    fn x_in_fg_resets_foreground_only() {
        let rendered = render_static_text(&StaticRenderSpec {
            text: "ab".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3), ColorOrClear::Clear]),
            bg_sequence: Some(vec![ColorOrClear::Rgb(4, 5, 6)]),
            tier: CapabilityTierName::Full,
            cycle_sequences: true,
        });

        assert_eq!(
            rendered,
            "\u{1b}[38;2;1;2;3m\u{1b}[48;2;4;5;6ma\u{1b}[39mb\u{1b}[0m"
        );
    }

    #[test]
    fn x_in_bg_resets_background_only() {
        let rendered = render_static_text(&StaticRenderSpec {
            text: "ab".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3)]),
            bg_sequence: Some(vec![ColorOrClear::Rgb(4, 5, 6), ColorOrClear::Clear]),
            tier: CapabilityTierName::Full,
            cycle_sequences: true,
        });

        assert_eq!(
            rendered,
            "\u{1b}[38;2;1;2;3m\u{1b}[48;2;4;5;6ma\u{1b}[49mb\u{1b}[0m"
        );
    }

    #[test]
    fn no_cycle_keeps_last_style_when_palette_runs_out() {
        let rendered = render_static_text(&StaticRenderSpec {
            text: "abcd".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3), ColorOrClear::Rgb(4, 5, 6)]),
            bg_sequence: None,
            tier: CapabilityTierName::Full,
            cycle_sequences: false,
        });

        assert_eq!(
            rendered,
            "\u{1b}[38;2;1;2;3ma\u{1b}[38;2;4;5;6mbcd\u{1b}[0m"
        );
    }

    #[test]
    fn newline_stepping_matches_previous_global_char_behavior() {
        let rendered = render_static_text(&StaticRenderSpec {
            text: "ab\nc".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Rgb(1, 2, 3), ColorOrClear::Rgb(4, 5, 6)]),
            bg_sequence: None,
            tier: CapabilityTierName::Full,
            cycle_sequences: false,
        });

        assert_eq!(
            rendered,
            "\u{1b}[38;2;1;2;3ma\u{1b}[38;2;4;5;6mb\nc\u{1b}[0m"
        );
    }
}
