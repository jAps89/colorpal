# WORKING_MEMORY.md

## Current goal
Add richer multi-frame or multi-object scene composition rules and broaden persisted-object support beyond minimal `TextObject` CRUD/play on top of the current single-object parser/materialized-document -> render-scene -> runtime one-shot pipeline.

## Current architecture state
- `pal-core`: domain model, validation, parser v0 pipeline, deferred overflow-application metadata for `Wrap`/`Fill`/`Handoff`, typed JSON persistence helpers, schema generation helpers, and reusable palette/colorpack catalog logic including resolved FG/BG palette sequences for static rendering.
- `pal-render`: render buffer batching, render-target placement/clear/restore metadata structures, scene/frame/line/segment composition helpers, adapters from `pal-core::MaterializedDocument`, carried deferred overflow metadata, and ANSI serialization that preserves static per-character FG/BG/reset stepping behavior.
- `pal-runtime`: terminal detection, capability tier selection, session identity, path resolution, workspace initialization, session schema generation, global object-catalog load/save helpers, validated global settings load/save helpers, and one-shot frame/scene serialization helpers with no terminal positioning or clear/restore execution.
- `pal-wizard`: root wizard menu metadata and direct jump tags.
- `pal-cli`: clap-based dispatcher with `pal init`, `pal -l`, a minimal line-based root wizard loop for no-args startup, settings CRUD/editing, palette CRUD, colorpack CRUD, minimal default-catalog `TextObject` CRUD, raw static `pal play --text --colorpack [--no-cycle]`, and minimal persisted `pal play <textobject-name>` routed through a scene-based one-shot pipeline.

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
- `DONE` Global settings model defaults and validation for `max_fps`, `force_tier`, `restore_mode`, `vs_safeguard`, and `debug_overlay`, with backward-compatible JSON deserialization defaults.
- `DONE` Minimal root wizard numeric fallback loop for `pal` with no args: menu print, line-based 1-char selection, `q`/Esc exit, invalid-input retry, and placeholder hints for the six root actions.
- `DONE` Palette CLI CRUD: `list`, `get`, `save`, `delete` using the persisted global object catalog.
- `DONE` ColorPack CLI CRUD: `list`, `get`, `save`, `delete` using the persisted global object catalog.
- `DONE` Settings CLI CRUD/edit surface: `pal settings get`, `pal settings get <key>`, `pal settings set <key> <value>`, and `pal settings edit` via `$EDITOR` or `nano` fallback with validate-then-atomic-save behavior.
- `DONE` Color parsing for palette save with `#RRGGBB`, `r,g,b`, and `X` clear entries.
- `DONE` ColorPack save validation for missing refs and refs to non-existent palettes.
- `DONE` Static ANSI renderer for RGB FG/BG, channel-specific reset/clear, one-buffer frame output, and per-character palette sequencing.
- `DONE` Render-target-aware `pal-render` frame/scene metadata with `RenderPlacement`, `RenderArea`, deferred `ClearPlan`/`RestorePlan`, styled segments/lines, and pure text-to-frame composition helpers.
- `DONE` Pure adapter/composition path from `pal-core::MaterializedDocument` into `pal-render` frames/scenes using clip-preview `output_lines` content plus carried deferred overflow metadata.
- `DONE` `pal-runtime` one-shot frame/scene serialization helpers that return or write the current static render string without cursor, clear, or restore execution.
- `DONE` Static `pal play --text <text> --colorpack <name>` path with persisted colorpack resolution, parser/materialization-when-safe scene composition, runtime one-shot serialization, independent FG/BG sequence application, `--no-cycle` clamp behavior, and runtime tier fallback to Plain text.
- `DONE` Minimal persisted `pal play <textobject-name>` path with global catalog lookup, first-colorpack resolution, placeholder-ref materialization, run-spec placement metadata carry-through, and graceful ignoring of unsupported advanced fields.
- `DONE` Minimal `TextObject` CLI CRUD in the default global catalog: `list`, `get`, `save`, `delete` with first-colorpack validation and atomic catalog persistence.
- `DONE` Initial docs and default JSON assets.

## Partially implemented
- `PARTIAL` Parser now completes macro expansion, scope/width metadata, replacement planning, Clip-mode materialization, and deferred `Wrap`/`Fill`/`Handoff` application planning, but final rendered output still uses clip-preview semantics until later render/runtime stages consume the new metadata.
- `PARTIAL` `pal-cli` now supports `init`, `-l`, a minimal line-based root wizard loop, settings CRUD/editing, palette CRUD, colorpack CRUD, minimal `TextObject` CRUD, and one-shot static play for raw text or persisted `TextObject`s, but prompt integration, debug overlay execution behavior, advanced object editing, and deeper wizard commands are still stubs.
- `PARTIAL` `pal-render` now has pure scene/frame composition, materialized-document adapters, and carried overflow metadata, but no cursor movement, clear/restore execution, overflow-policy execution, animation, or multi-object runtime composition yet.
- `PARTIAL` `pal-runtime` now serializes one-shot frames/scenes but does not execute cursor movement, clear/restore, or animation behavior.
- `PARTIAL` `pal-wizard` defines root menu metadata and tags, while the actual root numeric fallback loop currently lives in `pal-cli`; no cursor mode interaction exists yet.
- `PARTIAL` Object persistence now has typed file helpers, schemas, palette/colorpack CRUD flows, minimal `TextObject` CRUD/play, but not the full container workflow or reusable profile system.

## Deferred but KEEP
- `DEFERRED_KEEP` Container system selection/save flows.
- `DEFERRED_KEEP` AnimationProfiles persistence and full ColorPack switching intervals, timed selection policies, reversal behavior, and interpolation behavior.
- `DEFERRED_KEEP` RunSpec chaining, `WaitKey`, and prompt-placement semantics beyond basic types.
- `DEFERRED_KEEP` RenderTarget anchor/clear/restore execution rules.
- `DEFERRED_KEEP` Wizard context stack, palette wizard UX, cursor mode, and richer mandatory numeric fallback behavior beyond the current root loop.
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
- `pal play --text` now prefers the parser/materialization pipeline only when it preserves the current visible text exactly; parser-sensitive literals such as raw width override tokens intentionally fall back to direct text composition.
- Persisted `TextObject` play currently resolves only the first `ColorPackRef` and ignores advanced orchestration fields such as selection policy, actions, spawn rules, grids, and animation semantics.
- `pal text save` currently writes only the minimal `TextObject` subset; advanced fields remain absent until a richer editor/CRUD surface exists.
- Multiline scope writeback uses a pragmatic v0 rule for boundary empty lines around `(` / `)` scopes; that behavior is tested but may need refinement if more scope shapes are introduced.
- Session default assets are embedded at compile time for `pal init`; changes to asset JSON require rebuilds before runtime sees them.
- Palette and colorpack CRUD currently operate against the global default container metadata only; container selection/save flows are still deferred KEEP work.
- Static sequence rendering currently steps per Rust `char`; grapheme clusters and full display-width correctness remain deferred KEEP work.
- `pal settings edit` uses a temporary edit file and only atomically writes the canonical settings file after validation succeeds; user edits that fail validation are intentionally not applied to the canonical settings file.
- The root wizard loop is intentionally line-based for now; it does not use raw mode, single-keystroke capture, screen clearing, or cursor control.
- Remaining CLI stubs intentionally return success for unimplemented commands to keep the entry surface stable while deeper crates are built out.

## Next steps
1. Add richer multi-frame or multi-object scene composition rules on top of the new `pal-render` frame structures.
2. Decide how render/runtime should interpret carried deferred `Wrap`/`Fill`/`Handoff` metadata without breaking current clip-preview output.
3. Expand persisted object flows beyond minimal `TextObject` CRUD/play into richer play/load and editing support.
4. Move the root loop toward fuller wizard behavior and start the palette wizard with numeric fallback behavior.
5. Decide whether generated schemas should be checked into `schemas/` as build artifacts or kept helper-generated only.

## Last changed files
- `crates/pal-core/src/catalog.rs`
- `crates/pal-cli/src/lib.rs`
- `crates/pal-runtime/src/execute.rs`
- `crates/pal-runtime/src/lib.rs`
- `crates/pal-runtime/Cargo.toml`
- `crates/pal-render/src/lib.rs`
- `docs/architecture.md`
- `WORKING_MEMORY.md`
