use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::OverflowMode;

pub type MacroTable = BTreeMap<String, String>;
pub type PlaceholderValueTable = BTreeMap<String, PlaceholderValue>;

pub const DEFAULT_MAX_MACRO_EXPANSION_DEPTH: usize = 16;

#[derive(Debug, Clone, Copy)]
pub struct ParserOptions<'a> {
    pub macros: &'a MacroTable,
    pub max_macro_expansion_depth: usize,
}

impl<'a> ParserOptions<'a> {
    pub fn new(macros: &'a MacroTable) -> Self {
        Self {
            macros,
            max_macro_expansion_depth: DEFAULT_MAX_MACRO_EXPANSION_DEPTH,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ParserError {
    #[error("missing macro `{key}` in expansion path {expansion_path:?}")]
    MissingMacro {
        key: String,
        expansion_path: Vec<String>,
    },
    #[error("macro cycle detected: {cycle_path:?}")]
    MacroCycle { cycle_path: Vec<String> },
    #[error(
        "macro expansion depth exceeded for `{key}` at path {expansion_path:?}; max depth is {max_depth}"
    )]
    MaxExpansionDepthExceeded {
        key: String,
        expansion_path: Vec<String>,
        max_depth: usize,
    },
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ReplacementError {
    #[error("missing replacement value for placeholder `{key}`")]
    MissingPlaceholderValue { key: String },
    #[error("missing scope `{scope_id}` for placeholder `{key}`")]
    MissingScope { scope_id: usize, key: String },
}

#[derive(Debug, Clone)]
pub struct MaterializationOptions {
    pub overflow_mode: OverflowMode,
    pub missing_value_behavior: MissingValueBehavior,
}

impl Default for MaterializationOptions {
    fn default() -> Self {
        Self {
            overflow_mode: OverflowMode::Clip,
            missing_value_behavior: MissingValueBehavior::KeepOriginal,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MissingValueBehavior {
    KeepOriginal,
    Blank,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Document {
    pub source: String,
    pub expanded_source: String,
    pub line_starts: Vec<usize>,
    pub scopes: Vec<ScopeSpec>,
    pub diagnostics: Vec<ParserDiagnostic>,
    pub segments: Vec<Segment>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlaceholderValue {
    pub raw: String,
    pub lines: Vec<String>,
}

impl PlaceholderValue {
    pub fn new(raw: impl Into<String>) -> Self {
        let raw = raw.into();
        let lines = raw.split('\n').map(str::to_string).collect();
        Self { raw, lines }
    }
}

impl From<&str> for PlaceholderValue {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for PlaceholderValue {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReplacementPlan {
    pub scope_plans: Vec<ScopeReplacementPlan>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScopeReplacementPlan {
    pub scope_id: usize,
    pub target_range: Span,
    pub line_slots: Vec<ScopeLineSlot>,
    pub placeholders: Vec<PlaceholderReplacementPlan>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScopeLineSlot {
    pub line_index: usize,
    pub span: Span,
    pub target_width: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlaceholderReplacementPlan {
    pub key: String,
    pub placeholder_span: Span,
    pub width_behavior: PlaceholderWidthBehavior,
    pub source_lines: Vec<String>,
    pub assignments: Vec<ReplacementLineAssignment>,
    pub clipped_line_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReplacementLineAssignment {
    pub target_line_index: usize,
    pub target_width: usize,
    pub source_line_index: Option<usize>,
    pub mode: ReplacementLineMode,
    pub value: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReplacementLineMode {
    Exact,
    Fill,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MaterializedDocument {
    pub expanded_source: String,
    pub original_lines: Vec<String>,
    pub output_lines: Vec<String>,
    pub operations: Vec<OperationToken>,
    pub scope_outputs: Vec<MaterializedScopeOutput>,
    pub overflow_applications: Vec<ScopeOverflowApplication>,
    pub diagnostics: Vec<MaterializationDiagnostic>,
    pub overflow_mode: OverflowMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MaterializedScopeOutput {
    pub scope_id: usize,
    pub target_range: Span,
    pub line_outputs: Vec<MaterializedLineOutput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MaterializedLineOutput {
    pub line_index: usize,
    pub original: String,
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScopeOverflowApplication {
    pub scope_id: usize,
    pub target_range: Span,
    pub placeholders: Vec<PlaceholderOverflowApplication>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum PlaceholderOverflowApplication {
    Wrap(WrapOverflowApplication),
    Fill(FillOverflowApplication),
    Handoff(HandoffOverflowApplication),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WrapOverflowApplication {
    pub placeholder_key: String,
    pub queue: Vec<OverflowFragment>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FillOverflowApplication {
    pub placeholder_key: String,
    pub source_lines: Vec<String>,
    pub targets: Vec<FillLineTarget>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FillLineTarget {
    pub target_line_index: usize,
    pub target_width: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HandoffOverflowApplication {
    pub placeholder_key: String,
    pub pending: Vec<OverflowFragment>,
    pub neighbor_resolution: HandoffNeighborResolution,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HandoffNeighborResolution {
    Deferred,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OverflowFragment {
    pub kind: OverflowFragmentKind,
    pub source_line_index: usize,
    pub source_column: usize,
    pub value: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OverflowFragmentKind {
    WidthRemainder,
    ExtraLine,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MaterializationDiagnostic {
    pub kind: MaterializationDiagnosticKind,
    pub scope_id: Option<usize>,
    pub placeholder_key: Option<String>,
    pub line_index: Option<usize>,
    pub span: Option<Span>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MaterializationDiagnosticKind {
    MissingReplacementValue,
    ClippedWidth,
    ClippedHeight,
    DeferredOverflowApplication,
    MalformedScopeMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Segment {
    Text(TextSegment),
    Placeholder(PlaceholderToken),
    Operation(OperationToken),
    WidthOverride(WidthOverrideToken),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TextSegment {
    pub span: Span,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlaceholderToken {
    pub span: Span,
    pub scope_id: usize,
    pub replacement: PlaceholderReference,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlaceholderReference {
    pub key: String,
    pub width_behavior: PlaceholderWidthBehavior,
    pub intrinsic_width: usize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlaceholderWidthBehavior {
    NamePlusWrapper,
    WrapperOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OperationToken {
    pub span: Span,
    pub name: String,
    pub arg: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WidthOverrideToken {
    pub span: Span,
    pub width: u16,
    pub applied_scope_id: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScopeSpec {
    pub id: usize,
    pub range: ScopeRange,
    pub width_override: Option<WidthOverrideToken>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ParserDiagnostic {
    pub kind: ParserDiagnosticKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParserDiagnosticKind {
    UnmatchedOpeningParen,
    UnmatchedClosingParen,
    UnappliedWidthOverride,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub start_line: usize,
    pub end_line: usize,
}

pub type ScopeRange = Span;

pub fn parse_v0(input: &str, options: &ParserOptions<'_>) -> Result<Document, ParserError> {
    let expanded_source = expand_macros(input, options)?;
    let line_starts = collect_line_starts(&expanded_source);
    let (mut segments, mut diagnostics) = scan_segments(&expanded_source, &line_starts);
    let (balanced_scopes, scope_diagnostics) =
        collect_balanced_scopes(&expanded_source, &line_starts);
    diagnostics.extend(scope_diagnostics);
    let scopes =
        assign_scopes_and_width_overrides(&mut segments, &balanced_scopes, &mut diagnostics);

    Ok(Document {
        source: input.to_string(),
        expanded_source,
        line_starts,
        scopes,
        diagnostics,
        segments,
    })
}

pub fn build_replacement_plan(
    document: &Document,
    replacements: &PlaceholderValueTable,
) -> Result<ReplacementPlan, ReplacementError> {
    let mut scope_plans = document
        .scopes
        .iter()
        .map(|scope| ScopeReplacementPlan {
            scope_id: scope.id,
            target_range: scope_content_range(document, scope),
            line_slots: Vec::new(),
            placeholders: Vec::new(),
        })
        .collect::<Vec<_>>();

    for scope_plan in &mut scope_plans {
        let scope = &document.scopes[scope_plan.scope_id];
        scope_plan.line_slots = scope_line_slots(document, scope);
    }

    for placeholder in document
        .segments
        .iter()
        .filter_map(|segment| match segment {
            Segment::Placeholder(token) => Some(token),
            _ => None,
        })
    {
        let value = replacements
            .get(&placeholder.replacement.key)
            .ok_or_else(|| ReplacementError::MissingPlaceholderValue {
                key: placeholder.replacement.key.clone(),
            })?;
        let scope_plan = scope_plans
            .iter_mut()
            .find(|plan| plan.scope_id == placeholder.scope_id)
            .ok_or_else(|| ReplacementError::MissingScope {
                scope_id: placeholder.scope_id,
                key: placeholder.replacement.key.clone(),
            })?;

        scope_plan.placeholders.push(PlaceholderReplacementPlan {
            key: placeholder.replacement.key.clone(),
            placeholder_span: placeholder.span,
            width_behavior: placeholder.replacement.width_behavior,
            source_lines: value.lines.clone(),
            assignments: build_line_assignments(&scope_plan.line_slots, value),
            clipped_line_count: value
                .lines
                .len()
                .saturating_sub(scope_plan.line_slots.len()),
        });
    }

    Ok(ReplacementPlan { scope_plans })
}

pub fn materialize_replacement_plan(
    document: &Document,
    plan: &ReplacementPlan,
    options: &MaterializationOptions,
) -> MaterializedDocument {
    let original_lines = collect_source_lines(&document.expanded_source);
    let mut output_lines = original_lines.clone();
    let mut diagnostics = Vec::new();

    let overflow_applications = build_overflow_applications(plan, options);
    if options.overflow_mode != OverflowMode::Clip {
        diagnostics.push(MaterializationDiagnostic {
            kind: MaterializationDiagnosticKind::DeferredOverflowApplication,
            scope_id: None,
            placeholder_key: None,
            line_index: None,
            span: None,
            detail: Some(format!(
                "overflow mode {:?} captures pending Wrap/Fill/Handoff application metadata while output_lines remain a clip-based preview",
                options.overflow_mode
            )),
        });
    }

    let patches = build_line_patches(document, plan, &mut diagnostics);
    apply_line_patches(&mut output_lines, patches);
    let scope_outputs = collect_scope_outputs(plan, &original_lines, &output_lines);

    MaterializedDocument {
        expanded_source: document.expanded_source.clone(),
        original_lines,
        output_lines,
        operations: collect_operations(document),
        scope_outputs,
        overflow_applications,
        diagnostics,
        overflow_mode: options.overflow_mode.clone(),
    }
}

pub fn materialize_replacements(
    document: &Document,
    replacements: &PlaceholderValueTable,
    options: &MaterializationOptions,
) -> MaterializedDocument {
    let mut diagnostics = Vec::new();
    let plan = build_replacement_plan_lenient(document, replacements, options, &mut diagnostics);
    let mut materialized = materialize_replacement_plan(document, &plan, options);
    diagnostics.extend(materialized.diagnostics);
    materialized.diagnostics = diagnostics;
    materialized
}

fn expand_macros(input: &str, options: &ParserOptions<'_>) -> Result<String, ParserError> {
    let mut output = String::new();
    let mut stack = Vec::new();
    expand_macros_into(input, options, &mut stack, &mut output)?;
    Ok(output)
}

fn expand_macros_into(
    input: &str,
    options: &ParserOptions<'_>,
    stack: &mut Vec<String>,
    output: &mut String,
) -> Result<(), ParserError> {
    let mut cursor = 0usize;

    while cursor < input.len() {
        if let Some(next) = parse_escape_end(input, cursor) {
            output.push_str(&input[cursor..next]);
            cursor = next;
            continue;
        }

        if let Some(end) = parse_operation_end(input, cursor) {
            output.push_str(&input[cursor..end]);
            cursor = end;
            continue;
        }

        if let Some((key, end)) = parse_macro_key(input, cursor) {
            if let Some(existing_index) = stack.iter().position(|existing| existing == key) {
                let mut cycle_path = stack[existing_index..].to_vec();
                cycle_path.push(key.to_string());
                return Err(ParserError::MacroCycle { cycle_path });
            }

            if stack.len() >= options.max_macro_expansion_depth {
                let mut expansion_path = stack.clone();
                expansion_path.push(key.to_string());
                return Err(ParserError::MaxExpansionDepthExceeded {
                    key: key.to_string(),
                    expansion_path,
                    max_depth: options.max_macro_expansion_depth,
                });
            }

            let expansion = options
                .macros
                .get(key)
                .ok_or_else(|| ParserError::MissingMacro {
                    key: key.to_string(),
                    expansion_path: stack
                        .iter()
                        .cloned()
                        .chain(std::iter::once(key.to_string()))
                        .collect(),
                })?;

            stack.push(key.to_string());
            expand_macros_into(expansion, options, stack, output)?;
            stack.pop();
            cursor = end;
            continue;
        }

        let ch = next_char(input, cursor);
        output.push(ch);
        cursor += ch.len_utf8();
    }

    Ok(())
}

fn scan_segments(input: &str, line_starts: &[usize]) -> (Vec<Segment>, Vec<ParserDiagnostic>) {
    let mut segments = Vec::new();
    let mut diagnostics = Vec::new();
    let mut text = String::new();
    let mut text_start = 0usize;
    let mut cursor = 0usize;

    while cursor < input.len() {
        if let Some((literal, next)) = parse_escape_literal(input, cursor) {
            if text.is_empty() {
                text_start = cursor;
            }
            text.push(literal);
            cursor = next;
            continue;
        }

        if let Some((token, next)) = parse_operation_token(input, cursor, line_starts) {
            flush_text(
                &mut segments,
                &mut text,
                &mut text_start,
                cursor,
                line_starts,
            );
            segments.push(Segment::Operation(token));
            cursor = next;
            text_start = cursor;
            continue;
        }

        if let Some((token, next)) = parse_placeholder_token(input, cursor, line_starts) {
            flush_text(
                &mut segments,
                &mut text,
                &mut text_start,
                cursor,
                line_starts,
            );
            segments.push(Segment::Placeholder(token));
            cursor = next;
            text_start = cursor;
            continue;
        }

        if let Some((token, next)) = parse_width_override_token(input, cursor, line_starts) {
            flush_text(
                &mut segments,
                &mut text,
                &mut text_start,
                cursor,
                line_starts,
            );
            segments.push(Segment::WidthOverride(token));
            cursor = next;
            text_start = cursor;
            continue;
        }

        let ch = next_char(input, cursor);
        if text.is_empty() {
            text_start = cursor;
        }
        text.push(ch);
        cursor += ch.len_utf8();
    }

    flush_text(
        &mut segments,
        &mut text,
        &mut text_start,
        cursor,
        line_starts,
    );

    for segment in &segments {
        if let Segment::WidthOverride(token) = segment
            && token.applied_scope_id.is_none()
        {
            diagnostics.push(ParserDiagnostic {
                kind: ParserDiagnosticKind::UnappliedWidthOverride,
                span: token.span,
            });
        }
    }

    (segments, diagnostics)
}

fn assign_scopes_and_width_overrides(
    segments: &mut [Segment],
    balanced_scopes: &[ScopeRange],
    diagnostics: &mut Vec<ParserDiagnostic>,
) -> Vec<ScopeSpec> {
    let mut scopes = Vec::<ScopeSpec>::new();

    for index in 0..segments.len() {
        let (placeholder_span, placeholder_end) = match &segments[index] {
            Segment::Placeholder(token) => (token.span, token.span.end),
            _ => continue,
        };

        let scope_range = nearest_scope(placeholder_span, balanced_scopes).unwrap_or(Span {
            start: placeholder_span.start,
            end: placeholder_span.end,
            start_line: placeholder_span.start_line,
            end_line: placeholder_span.end_line,
        });
        let attachment_start = if scope_range.start == placeholder_span.start
            && scope_range.end == placeholder_span.end
        {
            placeholder_end
        } else {
            scope_range.end
        };

        let width_override = segments
            .iter()
            .enumerate()
            .find_map(|(width_index, segment)| match segment {
                Segment::WidthOverride(token)
                    if token.span.start == attachment_start && token.applied_scope_id.is_none() =>
                {
                    Some((width_index, token.clone()))
                }
                _ => None,
            });

        let scope_id = get_or_create_scope(&mut scopes, scope_range, width_override.clone());

        if let Some((width_index, _)) = width_override
            && let Segment::WidthOverride(token) = &mut segments[width_index]
        {
            token.applied_scope_id = Some(scope_id);
        }

        if let Segment::Placeholder(token) = &mut segments[index] {
            token.scope_id = scope_id;
        }
    }

    diagnostics.retain(|diagnostic| {
        if diagnostic.kind != ParserDiagnosticKind::UnappliedWidthOverride {
            return true;
        }

        !segments.iter().any(|segment| match segment {
            Segment::WidthOverride(token) => {
                token.span == diagnostic.span && token.applied_scope_id.is_some()
            }
            _ => false,
        })
    });

    scopes
}

fn get_or_create_scope(
    scopes: &mut Vec<ScopeSpec>,
    range: ScopeRange,
    width_override: Option<(usize, WidthOverrideToken)>,
) -> usize {
    if let Some(existing) = scopes
        .iter_mut()
        .find(|scope| scope.range.start == range.start && scope.range.end == range.end)
    {
        if existing.width_override.is_none() {
            existing.width_override = width_override.map(|(_, token)| token);
        }
        return existing.id;
    }

    let id = scopes.len();
    scopes.push(ScopeSpec {
        id,
        range,
        width_override: width_override.map(|(_, token)| token),
    });
    id
}

fn collect_balanced_scopes(
    input: &str,
    line_starts: &[usize],
) -> (Vec<ScopeRange>, Vec<ParserDiagnostic>) {
    let mut stack = Vec::<usize>::new();
    let mut scopes = Vec::new();
    let mut diagnostics = Vec::new();
    let mut cursor = 0usize;

    while cursor < input.len() {
        if let Some(next) = parse_escape_end(input, cursor) {
            cursor = next;
            continue;
        }

        if let Some(end) = parse_operation_end(input, cursor) {
            cursor = end;
            continue;
        }

        match next_char(input, cursor) {
            '(' => stack.push(cursor),
            ')' => {
                if let Some(start) = stack.pop() {
                    scopes.push(make_span(start, cursor + 1, line_starts));
                } else {
                    diagnostics.push(ParserDiagnostic {
                        kind: ParserDiagnosticKind::UnmatchedClosingParen,
                        span: make_span(cursor, cursor + 1, line_starts),
                    });
                }
            }
            _ => {}
        }
        cursor += next_char(input, cursor).len_utf8();
    }

    for start in stack {
        diagnostics.push(ParserDiagnostic {
            kind: ParserDiagnosticKind::UnmatchedOpeningParen,
            span: make_span(start, start + 1, line_starts),
        });
    }

    scopes.sort_by_key(|scope| scope.end - scope.start);
    (scopes, diagnostics)
}

fn scope_content_range(document: &Document, scope: &ScopeSpec) -> Span {
    let source = &document.expanded_source;
    let raw = &source[scope.range.start..scope.range.end];
    if raw.starts_with('(') && raw.ends_with(')') && scope.range.end > scope.range.start + 1 {
        make_span(
            scope.range.start + 1,
            scope.range.end - 1,
            &document.line_starts,
        )
    } else {
        scope.range
    }
}

fn scope_line_slots(document: &Document, scope: &ScopeSpec) -> Vec<ScopeLineSlot> {
    let content_range = scope_content_range(document, scope);
    let source_len = document.expanded_source.len();
    let mut line_spans = split_span_by_lines(content_range, &document.line_starts, source_len);
    if scope.range.start != content_range.start || scope.range.end != content_range.end {
        let closing_paren_offset = scope.range.end.saturating_sub(1);
        if content_range.end == closing_paren_offset {
            let closing_line = line_index_for_offset(&document.line_starts, closing_paren_offset);
            if line_spans
                .last()
                .is_none_or(|span| span.start_line != closing_line)
            {
                line_spans.push(Span {
                    start: closing_paren_offset,
                    end: closing_paren_offset,
                    start_line: closing_line,
                    end_line: closing_line,
                });
            }
        }
    }
    if line_spans.len() > 1
        && line_spans
            .first()
            .is_some_and(|span| span.start == span.end)
    {
        line_spans.remove(0);
    }

    let mut line_slots = line_spans
        .into_iter()
        .enumerate()
        .map(|(line_index, span)| ScopeLineSlot {
            line_index,
            target_width: scope
                .width_override
                .as_ref()
                .map(|token| usize::from(token.width))
                .unwrap_or_else(|| measure_source_width(&document.expanded_source, span)),
            span,
        })
        .collect::<Vec<_>>();

    if scope.width_override.is_none() {
        let fallback_width = line_slots
            .iter()
            .map(|slot| slot.target_width)
            .max()
            .unwrap_or(0);
        for slot in &mut line_slots {
            slot.target_width = fallback_width;
        }
    }

    line_slots
}

fn split_span_by_lines(span: Span, line_starts: &[usize], source_len: usize) -> Vec<Span> {
    let mut slots = Vec::new();

    for line_index in span.start_line..=span.end_line {
        let absolute_line_start = line_starts[line_index];
        let absolute_line_end = if line_index + 1 < line_starts.len() {
            line_starts[line_index + 1] - 1
        } else {
            source_len
        };
        let line_start = span.start.max(absolute_line_start);
        let line_end = span.end.min(absolute_line_end);
        slots.push(Span {
            start: line_start,
            end: line_end,
            start_line: line_index,
            end_line: line_index,
        });
    }

    slots
}

fn measure_source_width(source: &str, span: Span) -> usize {
    let mut width = 0usize;
    let mut cursor = span.start;

    while cursor < span.end {
        if let Some((_, next)) = parse_escape_literal(source, cursor)
            && next <= span.end
        {
            width += 1;
            cursor = next;
            continue;
        }

        if let Some(end) = parse_operation_end(source, cursor)
            && end <= span.end
        {
            cursor = end;
            continue;
        }

        if let Some((token, end)) = parse_width_override_token(source, cursor, &[0])
            && end <= span.end
        {
            let _ = token;
            cursor = end;
            continue;
        }

        if let Some((token, end)) = parse_placeholder_token(source, cursor, &[0])
            && end <= span.end
        {
            width += token.replacement.intrinsic_width;
            cursor = end;
            continue;
        }

        let ch = next_char(source, cursor);
        width += 1;
        cursor += ch.len_utf8();
    }

    width
}

fn build_line_assignments(
    line_slots: &[ScopeLineSlot],
    value: &PlaceholderValue,
) -> Vec<ReplacementLineAssignment> {
    line_slots
        .iter()
        .enumerate()
        .map(|(line_index, slot)| {
            if let Some(source_line) = value.lines.get(line_index) {
                ReplacementLineAssignment {
                    target_line_index: line_index,
                    target_width: slot.target_width,
                    source_line_index: Some(line_index),
                    mode: ReplacementLineMode::Exact,
                    value: source_line.clone(),
                }
            } else {
                ReplacementLineAssignment {
                    target_line_index: line_index,
                    target_width: slot.target_width,
                    source_line_index: None,
                    mode: ReplacementLineMode::Fill,
                    value: " ".repeat(slot.target_width),
                }
            }
        })
        .collect()
}

fn build_replacement_plan_lenient(
    document: &Document,
    replacements: &PlaceholderValueTable,
    options: &MaterializationOptions,
    diagnostics: &mut Vec<MaterializationDiagnostic>,
) -> ReplacementPlan {
    let mut scope_plans = document
        .scopes
        .iter()
        .map(|scope| ScopeReplacementPlan {
            scope_id: scope.id,
            target_range: scope_content_range(document, scope),
            line_slots: scope_line_slots(document, scope),
            placeholders: Vec::new(),
        })
        .collect::<Vec<_>>();

    for placeholder in document
        .segments
        .iter()
        .filter_map(|segment| match segment {
            Segment::Placeholder(token) => Some(token),
            _ => None,
        })
    {
        let Some(scope_plan) = scope_plans
            .iter_mut()
            .find(|plan| plan.scope_id == placeholder.scope_id)
        else {
            diagnostics.push(MaterializationDiagnostic {
                kind: MaterializationDiagnosticKind::MalformedScopeMetadata,
                scope_id: Some(placeholder.scope_id),
                placeholder_key: Some(placeholder.replacement.key.clone()),
                line_index: None,
                span: Some(placeholder.span),
                detail: Some("placeholder references a missing scope".to_string()),
            });
            continue;
        };

        let value = match replacements.get(&placeholder.replacement.key) {
            Some(value) => value.clone(),
            None => {
                diagnostics.push(MaterializationDiagnostic {
                    kind: MaterializationDiagnosticKind::MissingReplacementValue,
                    scope_id: Some(placeholder.scope_id),
                    placeholder_key: Some(placeholder.replacement.key.clone()),
                    line_index: None,
                    span: Some(placeholder.span),
                    detail: Some(match options.missing_value_behavior {
                        MissingValueBehavior::KeepOriginal => {
                            "kept original scope content".to_string()
                        }
                        MissingValueBehavior::Blank => "blanked scope content".to_string(),
                    }),
                });
                match options.missing_value_behavior {
                    MissingValueBehavior::KeepOriginal => continue,
                    MissingValueBehavior::Blank => PlaceholderValue::new(""),
                }
            }
        };

        scope_plan.placeholders.push(PlaceholderReplacementPlan {
            key: placeholder.replacement.key.clone(),
            placeholder_span: placeholder.span,
            width_behavior: placeholder.replacement.width_behavior,
            source_lines: value.lines.clone(),
            assignments: build_line_assignments(&scope_plan.line_slots, &value),
            clipped_line_count: value
                .lines
                .len()
                .saturating_sub(scope_plan.line_slots.len()),
        });
    }

    ReplacementPlan { scope_plans }
}

#[derive(Debug, Clone)]
struct LinePatch {
    line_index: usize,
    start: usize,
    end: usize,
    replacement: String,
    order: usize,
}

fn build_line_patches(
    document: &Document,
    plan: &ReplacementPlan,
    diagnostics: &mut Vec<MaterializationDiagnostic>,
) -> Vec<LinePatch> {
    let mut patches = width_override_removal_patches(document);
    let mut order = 0usize;

    for scope_plan in &plan.scope_plans {
        for placeholder in &scope_plan.placeholders {
            if placeholder.clipped_line_count > 0 {
                diagnostics.push(MaterializationDiagnostic {
                    kind: MaterializationDiagnosticKind::ClippedHeight,
                    scope_id: Some(scope_plan.scope_id),
                    placeholder_key: Some(placeholder.key.clone()),
                    line_index: None,
                    span: Some(placeholder.placeholder_span),
                    detail: Some(format!(
                        "{} extra replacement line(s) clipped",
                        placeholder.clipped_line_count
                    )),
                });
            }

            for (slot, assignment) in scope_plan
                .line_slots
                .iter()
                .zip(placeholder.assignments.iter())
            {
                let Some(&absolute_line_start) = document.line_starts.get(slot.span.start_line)
                else {
                    diagnostics.push(MaterializationDiagnostic {
                        kind: MaterializationDiagnosticKind::MalformedScopeMetadata,
                        scope_id: Some(scope_plan.scope_id),
                        placeholder_key: Some(placeholder.key.clone()),
                        line_index: Some(slot.span.start_line),
                        span: Some(slot.span),
                        detail: Some("line start missing for scope slot".to_string()),
                    });
                    continue;
                };

                let local_start = slot.span.start.saturating_sub(absolute_line_start);
                let local_end = slot.span.end.saturating_sub(absolute_line_start);
                if local_start > local_end {
                    diagnostics.push(MaterializationDiagnostic {
                        kind: MaterializationDiagnosticKind::MalformedScopeMetadata,
                        scope_id: Some(scope_plan.scope_id),
                        placeholder_key: Some(placeholder.key.clone()),
                        line_index: Some(slot.span.start_line),
                        span: Some(slot.span),
                        detail: Some("scope slot start is after end".to_string()),
                    });
                    continue;
                }

                let (replacement, clipped_chars) =
                    normalize_replacement_line(&assignment.value, assignment.target_width);
                if clipped_chars > 0 {
                    diagnostics.push(MaterializationDiagnostic {
                        kind: MaterializationDiagnosticKind::ClippedWidth,
                        scope_id: Some(scope_plan.scope_id),
                        placeholder_key: Some(placeholder.key.clone()),
                        line_index: Some(slot.span.start_line),
                        span: Some(slot.span),
                        detail: Some(format!(
                            "{} character(s) clipped to width {}",
                            clipped_chars, assignment.target_width
                        )),
                    });
                }

                patches.push(LinePatch {
                    line_index: slot.span.start_line,
                    start: local_start,
                    end: local_end,
                    replacement,
                    order,
                });
                order += 1;
            }
        }
    }

    patches
}

fn width_override_removal_patches(document: &Document) -> Vec<LinePatch> {
    document
        .segments
        .iter()
        .filter_map(|segment| match segment {
            Segment::WidthOverride(token) => Some(LinePatch {
                line_index: token.span.start_line,
                start: token
                    .span
                    .start
                    .saturating_sub(document.line_starts[token.span.start_line]),
                end: token
                    .span
                    .end
                    .saturating_sub(document.line_starts[token.span.start_line]),
                replacement: String::new(),
                order: usize::MAX,
            }),
            _ => None,
        })
        .collect()
}

fn apply_line_patches(lines: &mut [String], mut patches: Vec<LinePatch>) {
    patches.sort_by(|lhs, rhs| {
        rhs.line_index
            .cmp(&lhs.line_index)
            .then(rhs.start.cmp(&lhs.start))
            .then(rhs.order.cmp(&lhs.order))
    });

    for patch in patches {
        let Some(line) = lines.get_mut(patch.line_index) else {
            continue;
        };
        if patch.start > patch.end || patch.end > line.len() {
            continue;
        }
        line.replace_range(patch.start..patch.end, &patch.replacement);
    }
}

fn collect_scope_outputs(
    plan: &ReplacementPlan,
    original_lines: &[String],
    output_lines: &[String],
) -> Vec<MaterializedScopeOutput> {
    plan.scope_plans
        .iter()
        .map(|scope_plan| MaterializedScopeOutput {
            scope_id: scope_plan.scope_id,
            target_range: scope_plan.target_range,
            line_outputs: scope_plan
                .line_slots
                .iter()
                .filter_map(|slot| {
                    let line_index = slot.span.start_line;
                    Some(MaterializedLineOutput {
                        line_index,
                        original: original_lines.get(line_index)?.clone(),
                        output: output_lines.get(line_index)?.clone(),
                    })
                })
                .collect(),
        })
        .collect()
}

fn build_overflow_applications(
    plan: &ReplacementPlan,
    options: &MaterializationOptions,
) -> Vec<ScopeOverflowApplication> {
    if options.overflow_mode == OverflowMode::Clip {
        return Vec::new();
    }

    plan.scope_plans
        .iter()
        .filter_map(|scope_plan| {
            let placeholders = scope_plan
                .placeholders
                .iter()
                .filter_map(|placeholder| match options.overflow_mode {
                    OverflowMode::Clip => None,
                    OverflowMode::Wrap => {
                        let queue = collect_overflow_fragments(placeholder);
                        if queue.is_empty() {
                            None
                        } else {
                            Some(PlaceholderOverflowApplication::Wrap(
                                WrapOverflowApplication {
                                    placeholder_key: placeholder.key.clone(),
                                    queue,
                                },
                            ))
                        }
                    }
                    OverflowMode::Fill => {
                        let targets = collect_fill_targets(scope_plan, placeholder);
                        if targets.is_empty() {
                            None
                        } else {
                            Some(PlaceholderOverflowApplication::Fill(
                                FillOverflowApplication {
                                    placeholder_key: placeholder.key.clone(),
                                    source_lines: placeholder.source_lines.clone(),
                                    targets,
                                },
                            ))
                        }
                    }
                    OverflowMode::Handoff => {
                        let pending = collect_overflow_fragments(placeholder);
                        if pending.is_empty() {
                            None
                        } else {
                            Some(PlaceholderOverflowApplication::Handoff(
                                HandoffOverflowApplication {
                                    placeholder_key: placeholder.key.clone(),
                                    pending,
                                    neighbor_resolution: HandoffNeighborResolution::Deferred,
                                },
                            ))
                        }
                    }
                })
                .collect::<Vec<_>>();

            if placeholders.is_empty() {
                None
            } else {
                Some(ScopeOverflowApplication {
                    scope_id: scope_plan.scope_id,
                    target_range: scope_plan.target_range,
                    placeholders,
                })
            }
        })
        .collect()
}

fn collect_overflow_fragments(placeholder: &PlaceholderReplacementPlan) -> Vec<OverflowFragment> {
    let mut fragments = Vec::new();

    for assignment in &placeholder.assignments {
        let Some(source_line_index) = assignment.source_line_index else {
            continue;
        };

        let remainder = assignment
            .value
            .chars()
            .skip(assignment.target_width)
            .collect::<String>();
        if !remainder.is_empty() {
            fragments.push(OverflowFragment {
                kind: OverflowFragmentKind::WidthRemainder,
                source_line_index,
                source_column: assignment.target_width,
                value: remainder,
            });
        }
    }

    for (source_line_index, value) in placeholder
        .source_lines
        .iter()
        .enumerate()
        .skip(placeholder.assignments.len())
    {
        fragments.push(OverflowFragment {
            kind: OverflowFragmentKind::ExtraLine,
            source_line_index,
            source_column: 0,
            value: value.clone(),
        });
    }

    fragments
}

fn collect_fill_targets(
    scope_plan: &ScopeReplacementPlan,
    placeholder: &PlaceholderReplacementPlan,
) -> Vec<FillLineTarget> {
    if placeholder.source_lines.is_empty() {
        return Vec::new();
    }

    scope_plan
        .line_slots
        .iter()
        .enumerate()
        .filter_map(|(slot_index, slot)| {
            let source_line = placeholder
                .source_lines
                .get(slot_index)
                .or_else(|| placeholder.source_lines.first())?;
            let needs_fill = slot_index >= placeholder.source_lines.len()
                || source_line.chars().count() < slot.target_width;
            if needs_fill {
                Some(FillLineTarget {
                    target_line_index: slot.line_index,
                    target_width: slot.target_width,
                })
            } else {
                None
            }
        })
        .collect()
}

fn collect_operations(document: &Document) -> Vec<OperationToken> {
    document
        .segments
        .iter()
        .filter_map(|segment| match segment {
            Segment::Operation(token) => Some(token.clone()),
            _ => None,
        })
        .collect()
}

fn collect_source_lines(source: &str) -> Vec<String> {
    source.split('\n').map(str::to_string).collect()
}

fn normalize_replacement_line(value: &str, target_width: usize) -> (String, usize) {
    let char_count = value.chars().count();
    if char_count >= target_width {
        let clipped = char_count.saturating_sub(target_width);
        let clipped_value = value.chars().take(target_width).collect::<String>();
        (clipped_value, clipped)
    } else {
        (
            format!("{value}{}", " ".repeat(target_width - char_count)),
            0,
        )
    }
}

fn nearest_scope(span: Span, scopes: &[ScopeRange]) -> Option<ScopeRange> {
    scopes
        .iter()
        .copied()
        .find(|scope| scope.start < span.start && span.end < scope.end)
}

fn flush_text(
    segments: &mut Vec<Segment>,
    text: &mut String,
    text_start: &mut usize,
    text_end: usize,
    line_starts: &[usize],
) {
    if text.is_empty() {
        return;
    }

    segments.push(Segment::Text(TextSegment {
        span: make_span(*text_start, text_end, line_starts),
        value: std::mem::take(text),
    }));
}

fn parse_escape_literal(input: &str, cursor: usize) -> Option<(char, usize)> {
    if input.as_bytes().get(cursor) != Some(&b'\\') {
        return None;
    }

    let next = input[cursor + 1..].chars().next()?;
    matches!(next, '@' | '&' | '%' | '+' | '(' | ')' | '\\')
        .then_some((next, cursor + 1 + next.len_utf8()))
}

fn parse_escape_end(input: &str, cursor: usize) -> Option<usize> {
    parse_escape_literal(input, cursor).map(|(_, next)| next)
}

fn parse_operation_token(
    input: &str,
    cursor: usize,
    line_starts: &[usize],
) -> Option<(OperationToken, usize)> {
    let end = parse_operation_end(input, cursor)?;
    let raw = &input[cursor + 2..end - 2];
    let (name, arg) = raw
        .split_once(':')
        .map_or((raw, None), |(lhs, rhs)| (lhs, Some(rhs)));

    Some((
        OperationToken {
            span: make_span(cursor, end, line_starts),
            name: name.to_string(),
            arg: arg.map(str::to_string),
        },
        end,
    ))
}

fn parse_operation_end(input: &str, cursor: usize) -> Option<usize> {
    if !input[cursor..].starts_with("++") {
        return None;
    }

    let end = input[cursor + 2..].find("++")? + cursor + 4;
    let raw = &input[cursor + 2..end - 2];
    let (name, arg) = raw
        .split_once(':')
        .map_or((raw, None), |(lhs, rhs)| (lhs, Some(rhs)));

    if !is_operation_name(name) {
        return None;
    }
    if let Some(arg) = arg
        && !is_operation_arg(arg)
    {
        return None;
    }

    Some(end)
}

fn parse_macro_key(input: &str, cursor: usize) -> Option<(&str, usize)> {
    if input.as_bytes().get(cursor) != Some(&b'@') {
        return None;
    }

    let end = input[cursor + 1..].find('@')? + cursor + 2;
    let key = &input[cursor + 1..end - 1];
    if !(1..=3).contains(&key.len()) || !key.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return None;
    }

    Some((key, end))
}

fn parse_placeholder_token(
    input: &str,
    cursor: usize,
    line_starts: &[usize],
) -> Option<(PlaceholderToken, usize)> {
    let marker = *input.as_bytes().get(cursor)?;
    if marker != b'&' && marker != b'%' {
        return None;
    }

    let closing = char::from(marker);
    let end = input[cursor + 1..].find(closing)? + cursor + 2;
    let key = &input[cursor + 1..end - 1];
    if !(1..=10).contains(&key.len()) || !key.chars().all(|ch| ch.is_ascii_alphanumeric()) {
        return None;
    }

    let width_behavior = if marker == b'&' {
        PlaceholderWidthBehavior::NamePlusWrapper
    } else {
        PlaceholderWidthBehavior::WrapperOnly
    };
    let intrinsic_width = match width_behavior {
        PlaceholderWidthBehavior::NamePlusWrapper => key.len() + 2,
        PlaceholderWidthBehavior::WrapperOnly => 2,
    };

    Some((
        PlaceholderToken {
            span: make_span(cursor, end, line_starts),
            scope_id: usize::MAX,
            replacement: PlaceholderReference {
                key: key.to_string(),
                width_behavior,
                intrinsic_width,
            },
        },
        end,
    ))
}

fn parse_width_override_token(
    input: &str,
    cursor: usize,
    line_starts: &[usize],
) -> Option<(WidthOverrideToken, usize)> {
    if !input[cursor..].starts_with("+%") {
        return None;
    }

    let end = input[cursor + 2..].find('+')? + cursor + 3;
    let raw = &input[cursor + 2..end - 1];
    if raw.is_empty() || raw.len() > 4 || !raw.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }

    Some((
        WidthOverrideToken {
            span: make_span(cursor, end, line_starts),
            width: raw.parse().expect("validated numeric width"),
            applied_scope_id: None,
        },
        end,
    ))
}

fn collect_line_starts(input: &str) -> Vec<usize> {
    let mut line_starts = vec![0usize];
    for (index, ch) in input.char_indices() {
        if ch == '\n' && index + 1 < input.len() {
            line_starts.push(index + 1);
        }
    }
    line_starts
}

fn make_span(start: usize, end: usize, line_starts: &[usize]) -> Span {
    let end_probe = if end > start { end - 1 } else { start };
    Span {
        start,
        end,
        start_line: line_index_for_offset(line_starts, start),
        end_line: line_index_for_offset(line_starts, end_probe),
    }
}

fn line_index_for_offset(line_starts: &[usize], offset: usize) -> usize {
    match line_starts.binary_search(&offset) {
        Ok(index) => index,
        Err(index) => index.saturating_sub(1),
    }
}

fn next_char(input: &str, cursor: usize) -> char {
    input[cursor..]
        .chars()
        .next()
        .expect("cursor always points to a valid char boundary")
}

fn is_operation_name(value: &str) -> bool {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
}

fn is_operation_arg(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | ',' | ':' | '-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(input: &str, macros: &MacroTable) -> Result<Document, ParserError> {
        parse_v0(input, &ParserOptions::new(macros))
    }

    fn placeholders(document: &Document) -> Vec<&PlaceholderToken> {
        document
            .segments
            .iter()
            .filter_map(|segment| match segment {
                Segment::Placeholder(token) => Some(token),
                _ => None,
            })
            .collect()
    }

    fn operations(document: &Document) -> Vec<&OperationToken> {
        document
            .segments
            .iter()
            .filter_map(|segment| match segment {
                Segment::Operation(token) => Some(token),
                _ => None,
            })
            .collect()
    }

    fn width_overrides(document: &Document) -> Vec<&WidthOverrideToken> {
        document
            .segments
            .iter()
            .filter_map(|segment| match segment {
                Segment::WidthOverride(token) => Some(token),
                _ => None,
            })
            .collect()
    }

    fn replacement_plan(
        input: &str,
        macros: &MacroTable,
        replacements: &[(&str, &str)],
    ) -> Result<ReplacementPlan, ReplacementError> {
        let document = parse(input, macros).expect("parser should succeed");
        let replacements = replacements
            .iter()
            .map(|(key, value)| ((*key).to_string(), PlaceholderValue::from(*value)))
            .collect::<PlaceholderValueTable>();

        build_replacement_plan(&document, &replacements)
    }

    fn materialize(
        input: &str,
        macros: &MacroTable,
        replacements: &[(&str, &str)],
    ) -> MaterializedDocument {
        materialize_with_options(
            input,
            macros,
            replacements,
            MaterializationOptions::default(),
        )
    }

    fn materialize_with_options(
        input: &str,
        macros: &MacroTable,
        replacements: &[(&str, &str)],
        options: MaterializationOptions,
    ) -> MaterializedDocument {
        let document = parse(input, macros).expect("parser should succeed");
        let replacements = replacements
            .iter()
            .map(|(key, value)| ((*key).to_string(), PlaceholderValue::from(*value)))
            .collect::<PlaceholderValueTable>();

        materialize_replacements(&document, &replacements, &options)
    }

    #[test]
    fn expands_macro_simple() {
        let macros = MacroTable::from([("ab".to_string(), "hello".to_string())]);
        let document = parse("pre @ab@ post", &macros).expect("parser should succeed");

        assert_eq!(document.expanded_source, "pre hello post");
    }

    #[test]
    fn expands_nested_macro() {
        let macros = MacroTable::from([
            ("a".to_string(), "@b@".to_string()),
            ("b".to_string(), "++wrap++ (&nm&)".to_string()),
        ]);
        let document = parse("@a@", &macros).expect("parser should succeed");

        assert_eq!(document.expanded_source, "++wrap++ (&nm&)");
        assert_eq!(operations(&document)[0].name, "wrap");
        assert_eq!(placeholders(&document)[0].replacement.key, "nm");
    }

    #[test]
    fn detects_macro_cycle() {
        let macros = MacroTable::from([
            ("a".to_string(), "@b@".to_string()),
            ("b".to_string(), "@a@".to_string()),
        ]);

        assert_eq!(
            parse("@a@", &macros),
            Err(ParserError::MacroCycle {
                cycle_path: vec!["a".to_string(), "b".to_string(), "a".to_string()],
            })
        );
    }

    #[test]
    fn detects_missing_macro() {
        let macros = MacroTable::from([("a".to_string(), "@b@".to_string())]);

        assert_eq!(
            parse("@a@", &macros),
            Err(ParserError::MissingMacro {
                key: "b".to_string(),
                expansion_path: vec!["a".to_string(), "b".to_string()],
            })
        );
    }

    #[test]
    fn enforces_max_macro_expansion_depth() {
        let macros = MacroTable::from([
            ("a".to_string(), "@b@".to_string()),
            ("b".to_string(), "@c@".to_string()),
            ("c".to_string(), "done".to_string()),
        ]);

        assert_eq!(
            parse_v0(
                "@a@",
                &ParserOptions {
                    macros: &macros,
                    max_macro_expansion_depth: 2,
                }
            ),
            Err(ParserError::MaxExpansionDepthExceeded {
                key: "c".to_string(),
                expansion_path: vec!["a".to_string(), "b".to_string(), "c".to_string()],
                max_depth: 2,
            })
        );
    }

    #[test]
    fn ampersand_and_percent_placeholders_keep_distinct_width_behavior() {
        let macros = MacroTable::new();
        let document = parse("&name& %name%", &macros).expect("parser should succeed");
        let tokens = placeholders(&document);

        assert_eq!(
            tokens[0].replacement.width_behavior,
            PlaceholderWidthBehavior::NamePlusWrapper
        );
        assert_eq!(tokens[0].replacement.intrinsic_width, 6);
        assert_eq!(
            tokens[1].replacement.width_behavior,
            PlaceholderWidthBehavior::WrapperOnly
        );
        assert_eq!(tokens[1].replacement.intrinsic_width, 2);
    }

    #[test]
    fn finds_nearest_balanced_scope() {
        let macros = MacroTable::new();
        let document =
            parse("(outer (inner &name&)+%12+)", &macros).expect("parser should succeed");
        let placeholder = placeholders(&document)[0];
        let scope = &document.scopes[placeholder.scope_id];

        assert_eq!(
            scope.range,
            Span {
                start: 7,
                end: 21,
                start_line: 0,
                end_line: 0,
            }
        );
        assert_eq!(
            scope.width_override.as_ref().map(|token| token.width),
            Some(12)
        );
    }

    #[test]
    fn associates_direct_width_override() {
        let macros = MacroTable::new();
        let document = parse("&name&+%8+", &macros).expect("parser should succeed");
        let placeholder = placeholders(&document)[0];
        let scope = &document.scopes[placeholder.scope_id];
        let width_override = width_overrides(&document)[0];

        assert_eq!(
            scope.width_override.as_ref().map(|token| token.width),
            Some(8)
        );
        assert_eq!(width_override.applied_scope_id, Some(scope.id));
    }

    #[test]
    fn restores_escaped_token_literals() {
        let macros = MacroTable::new();
        let document = parse(r"\@ab@ \&name& \%raw% \+\+wrap\+\+ \+%12+ \(", &macros)
            .expect("parser should succeed");

        assert_eq!(placeholders(&document).len(), 0);
        assert_eq!(operations(&document).len(), 0);
        assert_eq!(width_overrides(&document).len(), 0);
        assert_eq!(document.segments.len(), 1);
        assert_eq!(
            document.segments[0],
            Segment::Text(TextSegment {
                span: Span {
                    start: 0,
                    end: 43,
                    start_line: 0,
                    end_line: 0,
                },
                value: "@ab@ &name& %raw% ++wrap++ +%12+ (".to_string(),
            })
        );
    }

    #[test]
    fn preserves_operation_tokens() {
        let macros = MacroTable::new();
        let document = parse("++wrap:torus++ ++clip++", &macros).expect("parser should succeed");
        let tokens = operations(&document);

        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0].name, "wrap");
        assert_eq!(tokens[0].arg.as_deref(), Some("torus"));
        assert_eq!(tokens[1].name, "clip");
        assert_eq!(tokens[1].arg, None);
    }

    #[test]
    fn multiline_input_stays_line_indexed() {
        let macros = MacroTable::new();
        let document =
            parse("one\n(two &name&)\n++clip++", &macros).expect("parser should succeed");
        let placeholder = placeholders(&document)[0];
        let operation = operations(&document)[0];

        assert_eq!(document.line_starts, vec![0, 4, 17]);
        assert_eq!(placeholder.span.start_line, 1);
        assert_eq!(operation.span.start_line, 2);
    }

    #[test]
    fn unmatched_scopes_produce_recoverable_diagnostics() {
        let macros = MacroTable::new();
        let document = parse("(broken &name&", &macros).expect("parser should succeed");

        assert!(
            document
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.kind == ParserDiagnosticKind::UnmatchedOpeningParen)
        );
        assert_eq!(placeholders(&document)[0].scope_id, 0);
    }

    #[test]
    fn builds_single_line_replacement_plan_for_token_scope() {
        let macros = MacroTable::new();
        let plan = replacement_plan(
            "&name& %raw%",
            &macros,
            &[("name", "alpha"), ("raw", "beta")],
        )
        .expect("replacement plan should succeed");

        assert_eq!(plan.scope_plans.len(), 2);
        assert_eq!(plan.scope_plans[0].line_slots[0].target_width, 6);
        assert_eq!(
            plan.scope_plans[0].placeholders[0].assignments[0].value,
            "alpha"
        );
        assert_eq!(plan.scope_plans[1].line_slots[0].target_width, 2);
        assert_eq!(
            plan.scope_plans[1].placeholders[0].assignments[0].value,
            "beta"
        );
    }

    #[test]
    fn multiline_replacement_fill_and_clip_follow_scope_lines() {
        let macros = MacroTable::new();
        let plan = replacement_plan(
            "(\n&body&\nslot\n)+%4+",
            &macros,
            &[("body", "top\nmid\nextra")],
        )
        .expect("replacement plan should succeed");
        let scope = &plan.scope_plans[0];
        let placeholder = &scope.placeholders[0];

        assert_eq!(scope.line_slots.len(), 3);
        assert_eq!(scope.line_slots[0].target_width, 4);
        assert_eq!(placeholder.assignments.len(), 3);
        assert_eq!(placeholder.assignments[0].value, "top");
        assert_eq!(placeholder.assignments[1].value, "mid");
        assert_eq!(placeholder.assignments[2].value, "extra");
        assert_eq!(placeholder.clipped_line_count, 0);
    }

    #[test]
    fn multiline_replacement_fills_missing_lines_with_spaces() {
        let macros = MacroTable::new();
        let plan = replacement_plan("(\n&body&\nslot\n)+%5+", &macros, &[("body", "only")])
            .expect("replacement plan should succeed");
        let placeholder = &plan.scope_plans[0].placeholders[0];

        assert_eq!(placeholder.assignments[0].value, "only");
        assert_eq!(placeholder.assignments[1].mode, ReplacementLineMode::Fill);
        assert_eq!(placeholder.assignments[1].value, "     ");
        assert_eq!(placeholder.assignments[2].mode, ReplacementLineMode::Fill);
        assert_eq!(placeholder.assignments[2].value, "     ");
    }

    #[test]
    fn multiline_replacement_clips_extra_lines() {
        let macros = MacroTable::new();
        let plan = replacement_plan("(\n&body&\n)+%3+", &macros, &[("body", "a\nb\nc\nd")])
            .expect("replacement plan should succeed");
        let placeholder = &plan.scope_plans[0].placeholders[0];

        assert_eq!(placeholder.assignments.len(), 2);
        assert_eq!(placeholder.assignments[0].value, "a");
        assert_eq!(placeholder.assignments[1].value, "b");
        assert_eq!(placeholder.clipped_line_count, 2);
    }

    #[test]
    fn materialization_preserves_text_outside_scope() {
        let macros = MacroTable::new();
        let materialized = materialize("before (&name&) after", &macros, &[("name", "alpha")]);

        assert_eq!(materialized.output_lines, vec!["before (alpha ) after"]);
    }

    #[test]
    fn materialization_replaces_scoped_text() {
        let macros = MacroTable::new();
        let materialized = materialize("(&name&)", &macros, &[("name", "alpha")]);

        assert_eq!(materialized.output_lines, vec!["(alpha )"]);
    }

    #[test]
    fn materialization_handles_multiline_replacement() {
        let macros = MacroTable::new();
        let materialized = materialize(
            "head(\n&body&\nslot\n)tail",
            &macros,
            &[("body", "top\nmid\nend")],
        );

        assert_eq!(
            materialized.output_lines,
            vec!["head(", "top   ", "mid   ", "end   )tail"]
        );
    }

    #[test]
    fn materialization_fills_missing_replacement_lines() {
        let macros = MacroTable::new();
        let materialized = materialize("(\n&body&\nslot\n)+%4+", &macros, &[("body", "one")]);

        assert_eq!(
            materialized.output_lines,
            vec!["(", "one ", "    ", "    )"]
        );
    }

    #[test]
    fn materialization_clips_too_wide_content() {
        let macros = MacroTable::new();
        let materialized = materialize("&name&", &macros, &[("name", "toolong")]);

        assert_eq!(materialized.output_lines, vec!["toolon"]);
        assert!(
            materialized
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.kind == MaterializationDiagnosticKind::ClippedWidth)
        );
    }

    #[test]
    fn materialization_clips_too_tall_content() {
        let macros = MacroTable::new();
        let materialized = materialize("(\n&body&\n)+%3+", &macros, &[("body", "a\nb\nc\nd")]);

        assert_eq!(materialized.output_lines, vec!["(", "a  ", "b  )"]);
        assert!(
            materialized
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.kind == MaterializationDiagnosticKind::ClippedHeight)
        );
    }

    #[test]
    fn materialization_width_override_changes_output_width() {
        let macros = MacroTable::new();
        let materialized = materialize("&name&+%3+", &macros, &[("name", "alpha")]);

        assert_eq!(materialized.output_lines, vec!["alp"]);
    }

    #[test]
    fn materialization_missing_replacement_keeps_original_scope_content_and_emits_diagnostic() {
        let macros = MacroTable::new();
        let materialized = materialize("before (&name&) after", &macros, &[]);

        assert_eq!(materialized.output_lines, vec!["before (&name&) after"]);
        assert!(materialized.diagnostics.iter().any(|diagnostic| {
            diagnostic.kind == MaterializationDiagnosticKind::MissingReplacementValue
                && diagnostic.placeholder_key.as_deref() == Some("name")
        }));
    }

    #[test]
    fn materialization_preserves_operation_metadata() {
        let macros = MacroTable::new();
        let materialized = materialize("++clip++ (&name&)", &macros, &[("name", "alpha")]);

        assert_eq!(materialized.operations.len(), 1);
        assert_eq!(materialized.operations[0].name, "clip");
        assert_eq!(materialized.output_lines, vec!["++clip++ (alpha )"]);
    }

    #[test]
    fn wrap_mode_collects_pending_overflow_queue() {
        let macros = MacroTable::new();
        let materialized = materialize_with_options(
            "(\n&body&\n)+%3+",
            &macros,
            &[("body", "alpha\nbeta\ngamma")],
            MaterializationOptions {
                overflow_mode: OverflowMode::Wrap,
                ..MaterializationOptions::default()
            },
        );

        assert_eq!(materialized.output_lines, vec!["(", "alp", "bet)"]);
        assert!(
            materialized
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.kind
                    == MaterializationDiagnosticKind::DeferredOverflowApplication)
        );
        assert_eq!(materialized.overflow_applications.len(), 1);

        let scope = &materialized.overflow_applications[0];
        assert_eq!(scope.scope_id, 0);
        assert_eq!(scope.placeholders.len(), 1);
        let PlaceholderOverflowApplication::Wrap(application) = &scope.placeholders[0] else {
            panic!("expected wrap overflow application");
        };

        assert_eq!(application.placeholder_key, "body");
        assert_eq!(
            application.queue,
            vec![
                OverflowFragment {
                    kind: OverflowFragmentKind::WidthRemainder,
                    source_line_index: 0,
                    source_column: 3,
                    value: "ha".to_string(),
                },
                OverflowFragment {
                    kind: OverflowFragmentKind::WidthRemainder,
                    source_line_index: 1,
                    source_column: 3,
                    value: "a".to_string(),
                },
                OverflowFragment {
                    kind: OverflowFragmentKind::ExtraLine,
                    source_line_index: 2,
                    source_column: 0,
                    value: "gamma".to_string(),
                },
            ]
        );
    }

    #[test]
    fn fill_mode_collects_repeat_targets() {
        let macros = MacroTable::new();
        let materialized = materialize_with_options(
            "(\n&body&\nslot\n)+%4+",
            &macros,
            &[("body", "ab")],
            MaterializationOptions {
                overflow_mode: OverflowMode::Fill,
                ..MaterializationOptions::default()
            },
        );

        assert_eq!(
            materialized.output_lines,
            vec!["(", "ab  ", "    ", "    )"]
        );
        assert_eq!(materialized.overflow_applications.len(), 1);

        let PlaceholderOverflowApplication::Fill(application) =
            &materialized.overflow_applications[0].placeholders[0]
        else {
            panic!("expected fill overflow application");
        };

        assert_eq!(application.placeholder_key, "body");
        assert_eq!(application.source_lines, vec!["ab".to_string()]);
        assert_eq!(
            application.targets,
            vec![
                FillLineTarget {
                    target_line_index: 0,
                    target_width: 4,
                },
                FillLineTarget {
                    target_line_index: 1,
                    target_width: 4,
                },
                FillLineTarget {
                    target_line_index: 2,
                    target_width: 4,
                },
            ]
        );
    }

    #[test]
    fn handoff_mode_collects_pending_neighbor_fragments() {
        let macros = MacroTable::new();
        let materialized = materialize_with_options(
            "&name&+%3+",
            &macros,
            &[("name", "alpha")],
            MaterializationOptions {
                overflow_mode: OverflowMode::Handoff,
                ..MaterializationOptions::default()
            },
        );

        assert_eq!(materialized.output_lines, vec!["alp"]);
        assert_eq!(materialized.overflow_applications.len(), 1);

        let PlaceholderOverflowApplication::Handoff(application) =
            &materialized.overflow_applications[0].placeholders[0]
        else {
            panic!("expected handoff overflow application");
        };

        assert_eq!(application.placeholder_key, "name");
        assert_eq!(
            application.pending,
            vec![OverflowFragment {
                kind: OverflowFragmentKind::WidthRemainder,
                source_line_index: 0,
                source_column: 3,
                value: "ha".to_string(),
            }]
        );
        assert_eq!(
            application.neighbor_resolution,
            HandoffNeighborResolution::Deferred
        );
    }
}
