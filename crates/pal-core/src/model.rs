use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ValidationError;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityTierName {
    Full,
    Safe,
    Static,
    Plain,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub max_fps: u16,
    pub animation_enabled: bool,
    pub force_tier: Option<CapabilityTierName>,
    pub restore_mode: RestoreMode,
    pub probe_cursor_control: bool,
    pub numeric_fallback_always: bool,
    pub vs_safeguard: bool,
    pub debug_overlay: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            max_fps: 30,
            animation_enabled: true,
            force_tier: None,
            restore_mode: RestoreMode::RestoreLastPalDrawn,
            probe_cursor_control: true,
            numeric_fallback_always: true,
            vs_safeguard: false,
            debug_overlay: false,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.max_fps == 0 {
            return Err(ValidationError::InvalidMaxFps);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ContainerMetadata {
    pub id: String,
    pub name: String,
}

impl Default for ContainerMetadata {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            name: "default".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ObjectCatalog {
    pub palette_containers: Vec<ContainerMetadata>,
    pub color_pack_containers: Vec<ContainerMetadata>,
    pub text_object_containers: Vec<ContainerMetadata>,
    pub grid_object_containers: Vec<ContainerMetadata>,
    pub palettes: Vec<Palette>,
    pub color_packs: Vec<ColorPack>,
    pub text_objects: Vec<TextObject>,
    pub grid_objects: Vec<GridObject>,
    #[serde(default)]
    pub randomizer_profiles: Vec<RandomizerProfile>,
}

impl Default for ObjectCatalog {
    fn default() -> Self {
        let default_container = ContainerMetadata::default();
        Self {
            palette_containers: vec![default_container.clone()],
            color_pack_containers: vec![default_container.clone()],
            text_object_containers: vec![default_container.clone()],
            grid_object_containers: vec![default_container],
            palettes: Vec::new(),
            color_packs: Vec::new(),
            text_objects: Vec::new(),
            grid_objects: Vec::new(),
            randomizer_profiles: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct U16Range {
    pub min: u16,
    pub max: u16,
}

impl U16Range {
    pub fn validate(&self, label: &'static str) -> Result<(), ValidationError> {
        if self.min > self.max {
            return Err(ValidationError::InvalidRange {
                label: label.to_string(),
                min: self.min,
                max: self.max,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RandomizerActionKind {
    ShiftLeft,
    ShiftRight,
    ShiftUp,
    ShiftDown,
    BounceHorizontal,
    BounceVertical,
    Blink,
    WaveHorizontal,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RandomizerProfile {
    pub name: String,
    #[serde(default)]
    pub action_pool: Vec<RandomizerActionKind>,
    pub interval_range: U16Range,
    pub start_range: U16Range,
    pub duration_range: U16Range,
    #[serde(default = "default_true")]
    pub duration_optional: bool,
    pub action_count_range: U16Range,
    pub phase_offset_range: U16Range,
}

fn default_true() -> bool {
    true
}

impl RandomizerProfile {
    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_name("randomizer profile", &self.name)?;
        if self.action_pool.is_empty() {
            return Err(ValidationError::EmptyRandomizerActionPool);
        }
        self.interval_range.validate("interval_range")?;
        self.start_range.validate("start_range")?;
        self.duration_range.validate("duration_range")?;
        self.action_count_range.validate("action_count_range")?;
        self.phase_offset_range.validate("phase_offset_range")?;
        if self.interval_range.min == 0 {
            return Err(ValidationError::InvalidRandomizerInterval);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ColorOrClear {
    Rgb(u8, u8, u8),
    Ansi256(u8),
    Ansi16(u8),
    Clear,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct Palette {
    pub id: String,
    pub name: String,
    pub fg_sequence: Option<Vec<ColorOrClear>>,
    pub bg_sequence: Option<Vec<ColorOrClear>>,
}

impl Palette {
    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_name("palette", &self.name)?;
        let has_fg = self
            .fg_sequence
            .as_ref()
            .is_some_and(|sequence| !sequence.is_empty());
        let has_bg = self
            .bg_sequence
            .as_ref()
            .is_some_and(|sequence| !sequence.is_empty());

        if has_fg || has_bg {
            Ok(())
        } else {
            Err(ValidationError::EmptyPalette)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ColorPackSelectionPolicy {
    Random,
    Sequence,
    Static,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InterpolationPolicy {
    None,
    Step,
    Linear,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ColorPack {
    pub id: String,
    pub name: String,
    pub palette_ref: Option<String>,
    pub fg_palette_ref: Option<String>,
    pub bg_palette_ref: Option<String>,
    pub selection_policy: Option<ColorPackSelectionPolicy>,
    pub interpolation_policy: Option<InterpolationPolicy>,
}

impl ColorPack {
    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_name("color pack", &self.name)?;
        let has_source = [
            self.palette_ref.as_deref(),
            self.fg_palette_ref.as_deref(),
            self.bg_palette_ref.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(|value| !value.trim().is_empty());

        if has_source {
            Ok(())
        } else {
            Err(ValidationError::EmptyColorPackSource)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ColorPackRef {
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ReferenceBinding {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ScopeBinding {
    pub key: String,
    pub width_override: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct GridBinding {
    pub grid_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct GridSubtreeRef {
    pub grid_id: String,
    pub depth: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct UniformGridTarget {
    pub rows: u16,
    pub cols: u16,
    pub cell_row: u16,
    pub cell_col: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OverflowMode {
    Clip,
    Wrap,
    Fill,
    Handoff,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
pub struct RenderPolicy {
    pub prefer_char_grid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
pub struct SpawnRule {
    pub target_grid_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct TextObject {
    pub id: String,
    pub name: String,
    pub text: String,
    pub refs: Vec<ReferenceBinding>,
    pub scopes: Vec<ScopeBinding>,
    pub color_packs: Vec<ColorPackRef>,
    pub color_pack_selection_policy: ColorPackSelectionPolicy,
    pub grid_bindings: Vec<GridBinding>,
    pub grid_subtrees: Vec<GridSubtreeRef>,
    pub uniform_grid_target: Option<UniformGridTarget>,
    pub overflow_policy: OverflowMode,
    pub render_policy: RenderPolicy,
    pub run_spec: Option<RunSpec>,
    pub spawn_rules: Vec<SpawnRule>,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GridKind {
    DefaultGrid,
    SavedGrid,
    RuntimeGrid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct GridObject {
    pub id: String,
    pub name: String,
    pub kind: GridKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RunSpec {
    pub animation_style: Option<String>,
    pub duration_ms: Option<u32>,
    pub duration_mode: DurationMode,
    pub interrupt_policy: InterruptPolicy,
    pub render_target: RenderTarget,
    pub clear_policy: ClearPolicy,
    pub restore_mode: RestoreMode,
    pub next: Option<String>,
    pub wait_key: Option<String>,
    pub prompt_placement: PromptPlacement,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DurationMode {
    Fixed,
    UntilKey,
    MinFixedThenKey,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InterruptPolicy {
    StopOnInputAvailable,
    StopOnResize,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    Top,
    Prompt,
    Cursor,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WidthMode {
    Full,
    Columns(u16),
    Range { left: u16, width: u16 },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HeightMode {
    Auto,
    Lines(u16),
    Range { top: u16, height: u16 },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClipPolicy {
    Clip,
    Overflow,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClearPolicy {
    None,
    ClearRect,
    ClearAbovePrompt(u16),
    ClearScreen,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RestorePolicy {
    LeaveCursorAtBottom,
    RestoreCursor,
    BackToPrompt,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RestoreMode {
    None,
    RestoreLastPalDrawn,
    AttemptBufferCapture,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PromptPlacement {
    NewLine,
    SameLineRedraw,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RenderTarget {
    pub anchor: Anchor,
    pub offset: i32,
    pub width_mode: WidthMode,
    pub height_mode: HeightMode,
    pub clip_policy: ClipPolicy,
    pub clear_policy: ClearPolicy,
    pub restore_policy: RestorePolicy,
    pub restore_mode: RestoreMode,
}

impl Default for RenderTarget {
    fn default() -> Self {
        Self {
            anchor: Anchor::Cursor,
            offset: 0,
            width_mode: WidthMode::Full,
            height_mode: HeightMode::Auto,
            clip_policy: ClipPolicy::Clip,
            clear_policy: ClearPolicy::None,
            restore_policy: RestorePolicy::LeaveCursorAtBottom,
            restore_mode: RestoreMode::RestoreLastPalDrawn,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct Action {
    pub id: String,
    pub kind: ActionKind,
    pub start_at_ms: Option<u32>,
    pub duration_ms: Option<u32>,
    pub easing: Option<Easing>,
    pub params: BTreeMap<String, String>,
    pub requires_representation: RepresentationRequirement,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    Wait,
    Move,
    Delete,
    Spawn,
    Teleport,
    Merge,
    ColorPhaseChange,
    SwitchColorPack,
    Glitch,
    Fade,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepresentationRequirement {
    SegmentGrid,
    RibbonGrid,
    CharGrid,
}

fn validate_name(entity: &'static str, value: &str) -> Result<(), ValidationError> {
    if value.trim().is_empty() {
        Err(ValidationError::EmptyName { entity })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_requires_color_content() {
        let palette = Palette {
            id: "palette-1".to_string(),
            name: "empty".to_string(),
            fg_sequence: None,
            bg_sequence: None,
        };

        assert_eq!(palette.validate(), Err(ValidationError::EmptyPalette));
    }

    #[test]
    fn palette_accepts_foreground_only() {
        let palette = Palette {
            id: "palette-1".to_string(),
            name: "fg".to_string(),
            fg_sequence: Some(vec![ColorOrClear::Ansi256(42)]),
            bg_sequence: None,
        };

        assert_eq!(palette.validate(), Ok(()));
    }

    #[test]
    fn color_pack_requires_effective_source() {
        let pack = ColorPack {
            id: "pack-1".to_string(),
            name: "missing".to_string(),
            palette_ref: None,
            fg_palette_ref: None,
            bg_palette_ref: None,
            selection_policy: None,
            interpolation_policy: None,
        };

        assert_eq!(pack.validate(), Err(ValidationError::EmptyColorPackSource));
    }

    #[test]
    fn object_catalog_starts_with_default_containers() {
        let catalog = ObjectCatalog::default();

        assert_eq!(catalog.palette_containers[0].name, "default");
        assert_eq!(catalog.grid_object_containers[0].id, "default");
    }

    #[test]
    fn settings_reject_zero_max_fps() {
        let settings = Settings {
            max_fps: 0,
            ..Settings::default()
        };

        assert_eq!(settings.validate(), Err(ValidationError::InvalidMaxFps));
    }
}
