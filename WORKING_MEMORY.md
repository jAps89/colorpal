# WORKING_MEMORY.md

## Current goal
Post-Milestone: add persistent named randomizer profiles (seeded default `matrix`) with CLI CRUD and preview playback selection via `--randomizer`.

## Current architecture state
- `pal-core`: domain model, validation, parser v0 pipeline, deferred overflow-application metadata for `Wrap`/`Fill`/`Handoff`, typed JSON persistence helpers, schema generation helpers, reusable palette/colorpack catalog logic including resolved FG/BG palette sequences for static rendering, and a minimal `UniformGridTarget` metadata struct attached to `TextObject`.
- `pal-core`: now also owns the persisted randomizer profile model (`RandomizerProfile`) and stores profiles inside the global `ObjectCatalog`.
- `pal-render`: render buffer batching, render-target placement/clear/restore metadata structures, scene/frame/line/segment composition helpers, adapters from `pal-core::MaterializedDocument`, carried deferred overflow metadata, ANSI serialization that preserves static per-character FG/BG/reset stepping behavior, phase-aware text/materialized scene composition helpers for finite animation loops, and reusable minimal motion APIs (`ActionMotionSpec`, `extract_motion_actions`, `apply_motion_actions_to_text/materialized`, `compose_*_with_phase_and_actions`) now covering `shift_*`, `bounce-horizontal`, `bounce-vertical`, `blink`, and `wave-horizontal`.
- `pal-runtime`: terminal detection, capability tier selection, session identity, path resolution, workspace initialization, session schema generation, global object-catalog load/save helpers, validated global settings load/save helpers, one-shot frame/scene serialization helpers, runtime-plan builders that preserve render-target placement/clear/restore metadata with opt-in safe ANSI execution for `Anchor::Top`, `Anchor::Cursor` row offsets, `ClearScreen`, and simple full-line `ClearRect`, plus frame-loop helpers with `max_fps` capping, stable frame separators, optional per-frame clear escalation for target execution, opt-in raw-mode preview playback that supports finite/infinite modes with optional minimal pause/resume/quit/randomize controls, and cursor hide/show wrapping for animation output.
- `pal-wizard`: root wizard menu metadata, direct jump tags, and palette wizard preset choice metadata for numeric fallback flows.
- `pal-cli`: clap-based dispatcher with `pal init`, `pal -l`, a minimal line-based root wizard loop for no-args startup, line-based `pal wizard colors`, line-based `pal wizard colorpack`, line-based `pal wizard text`, settings CRUD/editing, palette CRUD, colorpack CRUD, randomizer profile CRUD (`pal randomizer list|get|save|delete`), minimal default-catalog `TextObject` CRUD plus repeated `pal text save ... --action shift-left|shift-right|shift-up|shift-down|bounce-horizontal|bounce-vertical|blink|wave-horizontal[:interval:start:duration]` and optional `--grid ROWSxCOLS --cell R,C`, raw static `pal play --text --colorpack [--no-cycle]`, `pal play ... --debug-plan`, `pal play ... --execute-target`, animated `pal play ... --animate [--frames N] [--fps N] [--frame-separator TEXT] [--clear-each-frame] [--preview] [--loop] [--preview-controls] [--hide-cursor] [--randomize-on-start] [--randomizer NAME]`, and minimal persisted `pal play <textobject-name>` routed through a scene-based pipeline.

## Implemented
- `DONE` Rust workspace scaffold with expected crate split.
- `DONE` `Settings`, `SessionIdentity` support types, `Palette`, `ColorPack`, `TextObject`, `GridObject`, `Action`, `RunSpec`, and `RenderTarget` model foundations.
- `DONE` Palette validation and ColorPack effective-source validation.
- `DONE` Basic container metadata/object catalog defaults with the required `default` container.
- `DONE` Parser v0 macro expansion for `@abc@` with expansion table input, missing-macro errors, cycle detection, and max-depth enforcement.
- `DONE` Parser v0 tokenization for escapes, `&name&`, `%name%`, `++op++`, `++op:arg++`, and `+%N+`.
- `DONE` Parser v0 nearest balanced placeholder scope detection, direct `+%N+` association, line indexing, and recoverable unmatched-scope diagnostics.
- `DONE` Structured placeholder replacement metadata with width-behavior distinction between `&name&` and `%name%`.
- `DONE` Structured placeholder replacement planning with per-scope line slots, multiline line-to-scope mapping, fill-with-spaces behavior for missing lines, and clip counts for extra lines.
- `DONE` Parser materialization layer with preserved original expanded lines, Clip-mode scope writeback, width-override-driven substitution width, missing-value diagnostics, preserved operation metadata, and deferred non-`Clip` overflow application structures for `Wrap`, `Fill`, and `Handoff`.
- `DONE` Typed pretty-JSON persistence helpers for `Settings`, `ObjectCatalog`, `Palette`, `ColorPack`, `TextObject`, and `GridObject`, including parent-dir creation and atomic temp-write-then-rename behavior.
- `DONE` Schema generation helpers for `pal.settings.schema.json`, `pal.objects.schema.json`, and `cpal.session.schema.json`.
- `DONE` Runtime terminal detection from environment hints and capability tier selection with `force_tier` override.
- `DONE` `pal init` workspace/bootstrap flow for settings, global objects, and project session files using asset-backed canonical defaults.
- `DONE` Fresh `pal init` now seeds a minimal playable default catalog: one default `Palette`, one default `ColorPack`, and one default `TextObject` (`hello`) that plays through the existing one-shot pipeline.
- `DONE` Global settings model defaults and validation for `max_fps`, `force_tier`, `restore_mode`, `vs_safeguard`, and `debug_overlay`, with backward-compatible JSON deserialization defaults.
- `DONE` Minimal root wizard numeric fallback loop for `pal` with no args: menu print, line-based 1-char selection, `q`/Esc exit, invalid-input retry, and placeholder hints for the six root actions.
- `DONE` Minimal line-based `pal wizard colors` flow: preset color keys, `RGB` entry prompt, `X` clear entry, running sequence display, save prompt, `q`/Esc cancel, and palette persistence via the existing parser/save validation path.
- `DONE` Minimal line-based `pal wizard colorpack` flow: palette list with 1-char keys, FG/BG skip support, both-skipped rejection, save prompt, `q`/Esc cancel, and ColorPack persistence via the existing validation/save path.
- `DONE` Minimal line-based `pal wizard text` flow: name prompt, raw text prompt, ColorPack list with 1-char keys, single-ColorPack selection, `q`/Esc cancel, and TextObject persistence via the existing validation/save path.
- `DONE` Palette CLI CRUD: `list`, `get`, `save`, `delete` using the persisted global object catalog.
- `DONE` ColorPack CLI CRUD: `list`, `get`, `save`, `delete` using the persisted global object catalog.
- `DONE` Settings CLI CRUD/edit surface: `pal settings get`, `pal settings get <key>`, `pal settings set <key> <value>`, and `pal settings edit` via `$EDITOR` or `nano` fallback with validate-then-atomic-save behavior.
- `DONE` Color parsing for palette save with `#RRGGBB`, `r,g,b`, and `X` clear entries.
- `DONE` ColorPack save validation for missing refs and refs to non-existent palettes.
- `DONE` Static ANSI renderer for RGB FG/BG, channel-specific reset/clear, one-buffer frame output, and per-character palette sequencing.
- `DONE` Render-target-aware `pal-render` frame/scene metadata with `RenderPlacement`, `RenderArea`, deferred `ClearPlan`/`RestorePlan`, styled segments/lines, and pure text-to-frame composition helpers.
- `DONE` Pure adapter/composition path from `pal-core::MaterializedDocument` into `pal-render` frames/scenes using clip-preview `output_lines` content plus carried deferred overflow metadata.
- `DONE` `pal-runtime` one-shot frame/scene serialization helpers that return or write the current static render string without cursor, clear, or restore execution.
- `DONE` `pal-runtime` runtime-plan helpers that convert `RenderFrame`/`RenderScene` placement metadata into non-executing plans with target area, requested clear/restore data, and deferred execution notes.
- `DONE` Opt-in `pal play ... --debug-plan` output that exposes runtime planning metadata, executed cursor/clear actions, deferred notes, and overflow summaries without changing normal play output.
- `DONE` Opt-in `pal play ... --execute-target` execution path that performs safe ANSI row placement for `Anchor::Top` and `Anchor::Cursor`, executes `ClearScreen`, executes full-line `ClearRect` when the target area is representable without buffer capture, and still leaves restore and unsupported prompt/range clear behavior deferred.
- `DONE` Phase-aware `pal-render` composition helpers so repeated frames can advance FG/BG sequence stepping without changing text geometry or parser/materialization behavior.
- `DONE` `pal-runtime` finite frame-loop configuration/output helpers with requested-FPS to `max_fps` capping, stable frame separators, reusable per-frame scene execution, and optional forced `ClearScreen` escalation only when `--execute-target --clear-each-frame` is active and no safe target clear already executes.
- `DONE` Opt-in `pal-runtime` raw-mode finite preview loop for animation that reuses the existing per-frame execution path, polls for any key between frames, stops early when input arrives, and restores raw mode through a guard on exit/error.
- `DONE` Opt-in `pal-runtime` raw-mode infinite preview loop for animation (`--preview --loop`) that repeats the prepared frame sequence until keypress, reuses the existing preview/raw-mode guard path, and preserves cleanup on stop/error.
- `DONE` Opt-in `pal-runtime` preview controls mode (`--preview-controls`) for raw-mode animation preview: `Space` toggles pause/resume, `q`/`Esc`/`Ctrl+C` quits, and paused mode keeps polling without advancing frames.
- `DONE` Static `pal play --text <text> --colorpack <name>` path with persisted colorpack resolution, parser/materialization-when-safe scene composition, runtime one-shot serialization, independent FG/BG sequence application, `--no-cycle` clamp behavior, and runtime tier fallback to Plain text.
- `DONE` Minimal persisted `pal play <textobject-name>` path with global catalog lookup, first-colorpack resolution, placeholder-ref materialization, run-spec placement metadata carry-through, and graceful ignoring of unsupported advanced fields.
- `DONE` Minimal `TextObject` CLI CRUD in the default global catalog: `list`, `get`, `save`, `delete` with first-colorpack validation and atomic catalog persistence.
- `DONE` Minimal multi-action geometry animation support for persisted `TextObject` animation: ordered `ActionKind::Custom("shift_left"|"shift_right"|"shift_up"|"shift_down")` actions apply per-frame cumulative motion over a minimal `Vec<String>` multi-line buffer with per-action `frame_interval`, `frame_start`, and optional `frame_duration` windows; horizontal shifts are one-cell per trigger and vertical shifts move lines by one row per trigger while dropping the far edge and inserting an empty line on the opposite edge.
- `DONE` Motion-action extraction and per-frame execution ownership moved from `pal-cli` into `pal-render` with reusable APIs consumed by CLI play paths.
- `DONE` Minimal UniformGrid target support for persisted `TextObject`: save path accepts `--grid ROWSxCOLS --cell R,C`, validates bounds, persists `uniform_grid_target`, and playback offsets rendered output into the selected cell using simple content-derived cell dimensions.
- `DONE` Animation cursor visibility controls: `--hide-cursor` support for animated playback, preview path implies hide cursor, and runtime animation output/writer paths restore cursor visibility on normal and error exits.
- `DONE` Additional simple motion actions in `pal-render`: `bounce-horizontal`, `bounce-vertical`, `blink`, and `wave-horizontal` with existing interval/start/duration syntax and unsupported-action ignore behavior preserved.
- `DONE` Preview randomizer mode for `--animate --preview --preview-controls`: `r` now triggers immediate randomized preview regeneration, `--randomize-on-start` begins preview with randomized settings, and randomization is bounded to safe runtime-preview fields (color phase offset + supported motion action set with bounded interval/start/duration windows) without persistence.
- `DONE` Persistent randomizer profiles stored in the global `ObjectCatalog`, seeded with a default `matrix` profile at `pal init`, editable via `pal randomizer list|get|save|delete`, and selectable for preview randomization via `pal play ... --randomizer <name>` (with fallback to the built-in randomizer when not selected).
- `DONE` Animated `pal play ... --animate [--frames N] [--fps N] [--frame-separator TEXT] [--clear-each-frame] [--preview] [--loop] [--preview-controls]` playback for raw text or persisted `TextObject`s, with readable default non-target output, per-frame color phase advance, optional reuse of `--execute-target` target prefixes, opt-in raw-mode finite/infinite preview behavior, optional pause/resume/quit controls, and richer animation debug metadata (`loop_requested`, `loop_effective`, `preview_controls_enabled`, `supported_keys`, `stop_condition`).
- `DONE` Initial docs and default JSON assets.

## Partially implemented
- `PARTIAL` Parser now completes macro expansion, scope/width metadata, replacement planning, Clip-mode materialization, and deferred `Wrap`/`Fill`/`Handoff` application planning, but final rendered output still uses clip-preview semantics until later render/runtime stages consume the new metadata.
- `PARTIAL` `pal-cli` now supports `init`, `-l`, a minimal line-based root wizard loop, line-based `pal wizard colors`, line-based `pal wizard colorpack`, line-based `pal wizard text`, settings CRUD/editing, palette CRUD, colorpack CRUD, minimal `TextObject` CRUD including repeated window-aware `--action shift-left|shift-right|shift-up|shift-down|...:interval:start:duration` and optional `--grid/--cell` metadata on save, one-shot static play, finite phase-loop animation with separator/clear controls, opt-in raw-mode preview finite/infinite handling with optional controls mode, opt-in debug-plan inspection, and opt-in safe target execution, but prompt integration, debug overlay execution behavior, advanced object editing, and deeper wizard commands are still stubs.
- `PARTIAL` The default init catalog is intentionally minimal and only covers a single seeded `TextObject`; richer bootstrap content, container selection, and example packs remain deferred.
- `PARTIAL` `pal-render` now has pure scene/frame composition, materialized-document adapters, carried overflow metadata, phase-aware color stepping for finite frame loops, and minimal geometry motion ownership (horizontal + vertical with interval/start/duration windows); broader geometry animation, overflow-policy execution, or multi-object runtime composition is still deferred.
- `PARTIAL` `pal-runtime` now serializes one-shot frames/scenes, exposes runtime plans, can execute safe top/cursor row placement plus `ClearScreen` and simple full-line `ClearRect`, can batch/stream finite repeated frames with separators and optional forced clear, and can run raw-mode preview in finite or loop-until-key modes with simple pause/resume/quit controls, but still does not execute prompt-aware placement, restore behavior, unsupported clear policies, horizontal/range target placement, or richer input-aware animation behavior.
- `PARTIAL` `pal-runtime` now serializes one-shot frames/scenes, exposes runtime plans, can execute safe top/cursor row placement plus `ClearScreen` and simple full-line `ClearRect`, can batch/stream finite repeated frames with separators and optional forced clear, can run raw-mode preview in finite or loop-until-key modes with pause/resume/quit/randomize controls, and can hide/show cursor around animation playback; it still does not execute prompt-aware placement, restore behavior, unsupported clear policies, horizontal/range target placement, or richer input-aware animation behavior.
- `PARTIAL` `pal-wizard` now defines root/palette wizard metadata and tags, while the actual line-based wizard sessions currently live in `pal-cli`; no cursor mode interaction or context stack exists yet.
- `PARTIAL` Object persistence now has typed file helpers, schemas, palette/colorpack CRUD flows, minimal `TextObject` CRUD/play, but not the full container workflow or reusable profile system.

## Deferred but KEEP
- `DEFERRED_KEEP` Container system selection/save flows.
- `DEFERRED_KEEP` Richer default/example catalogs beyond the single seeded init object.
- `DEFERRED_KEEP` AnimationProfiles persistence and full ColorPack switching intervals, timed selection policies, reversal behavior, and interpolation behavior.
- `DEFERRED_KEEP` RunSpec chaining, `WaitKey`, and prompt-placement semantics beyond basic types.
- `DEFERRED_KEEP` Full RenderTarget anchor/clear/restore execution rules, especially prompt-aware placement, richer rect semantics, and restore capture.
- `DEFERRED_KEEP` Richer input-aware animation control, `StopOnInput` policies, configurable preview/wizard keymaps, and raw-mode runtime loops beyond the current finite stop-on-any-key, loop-until-key, and simple pause/resume controls.
- `DEFERRED_KEEP` Full action scheduler/execution matrix beyond minimal custom shift action support, including timing/easing semantics, action conflicts, and representation transitions.
- `DEFERRED_KEEP` Wizard context stack, palette wizard UX, cursor mode, and richer mandatory numeric fallback behavior beyond the current root loop.
- `DEFERRED_KEEP` Palette wizard live preview, background-sequence editing, and richer editing commands beyond append/save/cancel.
- `DEFERRED_KEEP` ColorPack wizard live preview, editing/reordering after initial selection, and full selection-policy/interpolation editing.
- `DEFERRED_KEEP` TextObject wizard live preview, multi-ColorPack editing, and advanced field editing for refs/scopes/run-spec/actions/grids.
- `DEFERRED_KEEP` GridSubtrees, depth layering, subtree mutation, and spawn/delete runtime behavior.
- `DEFERRED_KEEP` Advanced grid systems: quadtree, BSP, Voronoi, puzzle, split/reassembly, teleport merge, motion plans, same-size/border effects.
- `DEFERRED_KEEP` Dirty rect redraw, grapheme cluster support, advanced tmux probing, kitty backend hooks, optional ratatui components.
- `DEFERRED_KEEP` Legacy `vs_safeguard` is preserved as a compatibility setting name only; no Linux runtime behavior is attached to it in v0.

## Open design questions
- Default `max_fps` is currently assumed as `30`; the summary locks the setting but not the default value.
- `ObjectCatalog` preserves container metadata but not yet the full save/load workflow structure from the summary.
- `SessionIdentity` fields are intentionally conservative; richer session metadata may be needed once runtime rendering starts.
- How `pal-render` scenes should represent multi-object composition order and area interactions before cursor-aware execution begins still needs a final design.
- How `pal-render` and later runtime execution should consume carried deferred `Wrap`/`Fill`/`Handoff` metadata into concrete render-target behavior still needs a final execution design.
- Whether parser/materialization-safe detection in `pal play --text` should remain a conservative fallback rule or become explicit user-selectable behavior once object-backed play lands still needs a decision.
- Whether persisted `TextObject` play should continue using the first `ColorPackRef` only in v0 or expose a deterministic explicit selection rule sooner still needs a decision.
- Whether minimal `TextObject` save should continue writing only the simplest model subset or start initializing additional stable defaults such as `RunSpec` and placeholder scope bindings sooner still needs a decision.
- Whether static sequence stepping should remain Unicode-scalar based or move to grapheme-cluster stepping once Unicode width support lands is still open.
- Whether `restore_mode` should remain a pure global default/metadata setting until render targets are fully executed, or be wired sooner into static play flows, still needs a human decision.

## Known bugs / risks
- Parser spans and diagnostics are indexed against the post-expansion source, which is useful for semantic passes but means macro-expanded nodes do not retain original-callsite span provenance yet.
- Materialization still renders `output_lines` with clip-preview semantics; `Wrap`, `Fill`, and `Handoff` now emit deferred application metadata that later render/runtime stages must honor.
- `pal-render` now carries clear/restore, placement, and overflow metadata, but no terminal execution layer consumes it yet; rendering output is still plain ANSI text serialization of clip-preview content only.
- `pal-runtime` now preserves placement, clear, and restore intent in `RuntimePlan`; safe top/cursor row placement, `ClearScreen`, and simple full-line `ClearRect` execute, but prompt-aware placement, restore, and richer rect/area semantics still remain deferred.
- `pal play --debug-plan` now reports runtime intent, executed cursor/clear actions, separator/clear-each-frame animation metadata, and overflow summaries through pretty JSON, but restore and unsupported placement/clear requests still remain deferred.
- `pal play --execute-target` now executes `Anchor::Top`, `Anchor::Cursor` row offsets, `ClearScreen`, and simple full-line `ClearRect`, but `ClearAbovePrompt`, prompt-anchor placement, horizontal/range area placement, and all restore behavior remain deferred.
- `pal play --animate` now supports per-frame FG/BG sequence phase advance plus ordered minimal `shift_left`/`shift_right`/`shift_up`/`shift_down` text motion with per-action intervals and optional start/duration frame windows for supported persisted custom actions via `pal-render` motion APIs, but it still does not execute broader action timing, grids, overflow application, or restore behavior.
- `pal play --animate --preview` now supports finite and `--loop` infinite raw-mode playback, and optional `--preview-controls` for pause/resume plus explicit quit keys; plain `--animate` remains non-raw and there is still no prompt-anchor tracking or full input-control system.
- `pal play --animate --preview --preview-controls` now supports `r` randomization and `--randomize-on-start`, but randomization is intentionally non-persistent and bounded to preview-safe fields.
- `pal play --animate --preview [--loop] [--preview-controls]` depends on `crossterm` raw mode succeeding in the current terminal; the debug-plan path reports preview/loop/control intent but does not probe terminal support.
- Cursor-hide restore is best-effort in write paths: if terminal writes fail while emitting show-cursor ANSI, restoration may fail with an IO error.
- Randomizer profile validation is intentionally minimal: ranges are validated for bounds and interval min >= 1, but the model does not yet express weighting/probability or richer constraints.
- `--clear-each-frame` currently escalates only to safe `ClearScreen` when target execution is enabled and no safe target clear already runs; it does not make deferred prompt/range clear policies executable.
- `pal play --text` now prefers the parser/materialization pipeline only when it preserves the current visible text exactly; parser-sensitive literals such as raw width override tokens intentionally fall back to direct text composition.
- Persisted `TextObject` play currently resolves only the first `ColorPackRef`; it executes only minimal ordered custom shift actions (horizontal + vertical) with interval/start/duration frame-window metadata during animation and continues to ignore advanced orchestration fields such as selection policy, spawn rules, grids, and richer action semantics.
- Persisted `TextObject` play currently resolves only the first `ColorPackRef`; it executes minimal ordered custom shift actions (horizontal + vertical) with interval/start/duration frame-window metadata and supports only a simple `UniformGridTarget` cell offset path; advanced orchestration fields such as selection policy, spawn rules, full grid systems, and richer action semantics remain deferred.
- `pal text save` now supports repeated minimal `--action shift-left|shift-right|shift-up|shift-down|...:interval:start:duration` entries, optional `--grid ROWSxCOLS --cell R,C`, and persists per-action frame-window params plus `uniform_grid_target`, but most advanced fields still remain absent until a richer editor/CRUD surface exists.
- Multiline scope writeback uses a pragmatic v0 rule for boundary empty lines around `(` / `)` scopes; that behavior is tested but may need refinement if more scope shapes are introduced.
- Session default assets are embedded at compile time for `pal init`; changes to asset JSON require rebuilds before runtime sees them.
- Fresh-init playability currently depends on the embedded asset staying internally consistent across palette/colorpack/text-object refs; tests now cover the minimal path but not richer asset expansion yet.
- Palette and colorpack CRUD currently operate against the global default container metadata only; container selection/save flows are still deferred KEEP work.
- Static sequence rendering currently steps per Rust `char`; grapheme clusters and full display-width correctness remain deferred KEEP work.
- `pal settings edit` uses a temporary edit file and only atomically writes the canonical settings file after validation succeeds; user edits that fail validation are intentionally not applied to the canonical settings file.
- The root wizard loop is intentionally line-based for now; it does not use raw mode, single-keystroke capture, screen clearing, or cursor control.
- The palette wizard is intentionally FG-sequence-only in this first pass; it reuses existing color parsing and palette save validation but does not edit BG sequences yet.
- The ColorPack wizard is intentionally minimal in this first pass; it only binds direct FG/BG palette refs and does not edit selection policy or interpolation metadata.
- The TextObject wizard is intentionally minimal in this first pass; it only captures name, raw text, and one ColorPack reference, and it does not edit refs/scopes/actions/grids/run-spec.
- `pal wizard colors` interactive behavior currently routes through the CLI runtime path, while the library-style `run_with_in` helper still remains non-interactive.
- `pal wizard colorpack` assigns 1-char palette keys from the alphabetically sorted palette list; `q` remains reserved for cancel and is intentionally not used as a palette key.
- `pal wizard text` assigns 1-char ColorPack keys from the alphabetically sorted ColorPack list and requires exactly one ColorPack selection.
- Remaining CLI stubs intentionally return success for unimplemented commands to keep the entry surface stable while deeper crates are built out.
- `RESUME_CONTEXT.md` is stale (still references Milestone 1/2) and should be refreshed before the next resume handoff.
- UniformGrid placement is intentionally minimal: it offsets output into a target cell via simple content-derived cell dimensions and does not yet provide full grid rasterization, collision, movement between cells, or nested-grid behavior.

## Next steps
1. Add richer multi-frame or multi-object scene composition rules on top of the new `pal-render` frame structures.
2. Decide how render/runtime should interpret carried deferred `Wrap`/`Fill`/`Handoff` metadata without breaking current clip-preview output.
3. Expand persisted object flows beyond minimal `TextObject` CRUD/play into richer play/load and editing support.
4. Decide how minimal ordered horizontal/vertical shift actions plus interval/start/duration frame windows should evolve into a broader action/grid/object animation model without breaking the current scene/runtime pipeline.
5. Decide how preview hooks (finite, loop, pause/resume/quit/randomize) should evolve into richer `StopOnInput`, key policy, and wizard/live-preview behavior without consuming normal shell input incorrectly.
6. Decide how runtime plans, `--debug-plan`, and `--execute-target` should evolve from safe row placement/full-line clear execution into prompt-aware placement, richer clear semantics, and restore behavior.
7. Decide whether generated schemas should be checked into `schemas/` as build artifacts or kept helper-generated only.

## Last changed files
- `crates/pal-cli/src/lib.rs`
- `crates/pal-core/src/model.rs`
- `crates/pal-core/src/catalog.rs`
- `crates/pal-render/src/lib.rs`
- `crates/pal-runtime/src/execute.rs`
- `crates/pal-runtime/src/init.rs`
- `docs/architecture.md`
- `WORKING_MEMORY.md`
- `crates/pal-runtime/src/lib.rs`
