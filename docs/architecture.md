# Architecture

## Implemented

- Rust workspace with `pal-core`, `pal-render`, `pal-runtime`, `pal-wizard`, and `pal-cli`
- Core domain types for settings, palette/color pack, text/grid object basics, actions, run specs, render targets, and a minimal `UniformGridTarget` on `TextObject`
- Core persisted randomizer profiles (`RandomizerProfile`) stored in the global `ObjectCatalog` for deterministic, bounded preview randomization without a scheduler
- Parser v0 tokenization foundation for escapes, macros, placeholders, operations, width overrides, and placeholder scope detection
- Parser materialization metadata for deferred non-`Clip` overflow application planning across `Wrap`, `Fill`, and `Handoff`
- `pal-render` frame/scene composition with render-target placement metadata, deferred clear/restore plans, carried-through deferred overflow metadata from `pal-core`, ANSI serialization that preserves the existing static text output behavior, phase-aware text/materialized scene composition helpers for finite animation loops, and minimal reusable motion-action extraction/execution (`shift_*`, `bounce-horizontal`, `bounce-vertical`, `blink`, `wave-horizontal`) with interval/start/duration windows applied per frame
- `pal-runtime` one-shot frame/scene serialization helpers plus runtime-plan builders that preserve placement, clear, and restore intent for the current-terminal static pipeline, with opt-in safe ANSI execution for `Anchor::Top`, `Anchor::Cursor` row offsets, `ClearScreen`, and full-line `ClearRect` cases, plus frame-loop helpers with `max_fps` capping, stable frame separators for non-target animation, optional per-frame clear escalation for target execution, raw-mode preview playback that supports finite stop-on-key or infinite loop-until-key modes with optional pause/resume/quit/randomize controls, and optional hide/show cursor wrapping around animation output
- Runtime environment detection, capability-tier selection, project path resolution, and `pal init` bootstrap that seeds a minimal playable default palette/colorpack/text-object catalog on fresh init
- CLI command surface with `pal init`, `pal -l`, palette/colorpack CRUD, randomizer profile CRUD (`pal randomizer list|get|save|delete`), minimal `TextObject` CRUD in the default global catalog, static `pal play --text --colorpack`, minimal persisted `pal play <textobject-name>` routed through the parser/materialized render-scene pipeline, opt-in `pal play --debug-plan`, opt-in `pal play --execute-target`, animated playback via `pal play --animate [--frames N] [--fps N] [--frame-separator TEXT] [--clear-each-frame] [--preview] [--loop] [--preview-controls] [--hide-cursor] [--randomize-on-start] [--randomizer NAME]`, minimal repeated text action save via `pal text save ... --action shift-left|shift-right|shift-up|shift-down|bounce-horizontal|bounce-vertical|blink|wave-horizontal[:interval:start:duration]` plus optional `--grid ROWSxCOLS --cell R,C`, and line-based `pal wizard colors`, `pal wizard colorpack`, and `pal wizard text` builders with numeric fallback only
- Preview randomizer behavior in controls mode: pressing `r` during `--animate --preview --preview-controls` immediately regenerates preview scenes with bounded randomized color-phase offset plus randomized supported motion-action specs (non-persistent, deterministic helper-backed for tests); debug-plan exposes `randomizer_enabled`, `randomize_on_start`, and `supported_randomized_fields`
- When `--randomizer NAME` is provided, preview `r` and `--randomize-on-start` use the persisted profile bounds/action pool; when omitted, the built-in defaults remain the fallback
- Minimal geometry animation action support for persisted `TextObject` play: ordered `ActionKind::Custom("shift_left"|"shift_right"|"shift_up"|"shift_down")` actions are extracted and executed by `pal-render` during animation with per-action frame windows (`frame_start` + optional `frame_duration`) and per-action interval gating (`frame_interval`) over a simple `Vec<String>` multi-line buffer; interval triggering is relative to each action start frame and one-shot play remains phase-0/static
- Minimal UniformGrid playback support for persisted `TextObject` play: when `uniform_grid_target` is set, output is offset to the selected cell using simple per-frame derived cell size from the rendered content; clipping/simplified layout is intentional and no cross-cell movement/collision logic is implemented

## Planned / KEEP

- Full container system flows, reusable animation profiles, full ColorPack switching behavior, and scene runner chaining
- Prompt-aware placement, restore execution, restore-last-pal-drawn behavior, richer clear execution beyond safe full-line `ClearRect`, geometry/action-driven animation beyond color-phase plus minimal line/character shift actions, and capability-gated input-aware animation control beyond the current preview stop-on-key, loop-until-key, and minimal pause/resume hooks
- Wizard cursor mode, richer numeric fallback flows beyond the current root/palette/colorpack/text builders, and context stack implementation
- Parser replacement overflow execution beyond the current clip-preview materialization output now carried into render frames/scenes as deferred metadata only

## Future

- Dirty-rect redraw, advanced grid systems, quadtree/voronoi behaviors, kitty-specific hooks, and grapheme-aware width handling

## Obsolete

- Windows/VS RawUI as a core architecture dependency
