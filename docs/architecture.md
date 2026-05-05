# Architecture

## Implemented

- Rust workspace with `pal-core`, `pal-render`, `pal-runtime`, `pal-wizard`, and `pal-cli`
- Core domain types for settings, palette/color pack, text/grid object basics, actions, run specs, and render targets
- Parser v0 tokenization foundation for escapes, macros, placeholders, operations, width overrides, and placeholder scope detection
- Parser materialization metadata for deferred non-`Clip` overflow application planning across `Wrap`, `Fill`, and `Handoff`
- `pal-render` frame/scene composition with render-target placement metadata, deferred clear/restore plans, carried-through deferred overflow metadata from `pal-core`, and ANSI serialization that preserves the existing static text output behavior
- `pal-runtime` one-shot frame/scene serialization helpers for the current-terminal static pipeline, without cursor, clear, or restore execution
- Runtime environment detection, capability-tier selection, project path resolution, and `pal init` bootstrap
- CLI command surface with `pal init`, `pal -l`, palette/colorpack CRUD, minimal `TextObject` CRUD in the default global catalog, static `pal play --text --colorpack`, and minimal persisted `pal play <textobject-name>` routed through the parser/materialized render-scene pipeline

## Planned / KEEP

- Full container system flows, reusable animation profiles, full ColorPack switching behavior, and scene runner chaining
- Cursor movement, clear/restore execution, restore-last-pal-drawn behavior, and capability-gated animation executor
- Wizard cursor mode, numeric fallback flows, and context stack implementation
- Parser replacement overflow execution beyond the current clip-preview materialization output now carried into render frames/scenes as deferred metadata only

## Future

- Dirty-rect redraw, advanced grid systems, quadtree/voronoi behaviors, kitty-specific hooks, and grapheme-aware width handling

## Obsolete

- Windows/VS RawUI as a core architecture dependency
