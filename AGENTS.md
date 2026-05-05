# AGENTS.md — pal/colorpal Codex Working Rules

## Project goal

Build `pal/colorpal` as a Linux-first, Rust-first, ANSI-first terminal effects engine.

The project creates composable, colorful, animated terminal text/scenes for headers, prompts, banners, widgets, previews, and text/grid animations.

The current canonical plan is:

- `colorpal.summary.txt`

Older PowerShell/Windows summaries are legacy design references. Do not silently delete their feature ideas. Reclassify them as `Core`, `Extended KEEP`, `Future`, or `Legacy/Obsolete`.

## Prime directive

Do not lose features.

When simplifying for v0, keep non-v0 features documented as `Extended KEEP` or `Future`, unless they are explicitly marked obsolete.

Do not replace the plan with a smaller plan without recording what was deferred.

## Implementation style

Prefer small, reviewable commits/patches.

Each task should produce one of:

- working code
- tests
- schema/types
- documentation update
- explicit TODO entry in working memory

Do not make broad rewrites unless required.

Do not invent a different architecture without documenting the reason and updating working memory.

## Rust workspace target

Expected workspace shape:

```text
pal/
  Cargo.toml
  crates/
    pal-core/
    pal-render/
    pal-runtime/
    pal-wizard/
    pal-cli/
  assets/
    defaults/
  schemas/
  examples/
  docs/
  WORKING_MEMORY.md
```

Crate responsibilities:

```text
pal-core:
  Domain model only.
  No terminal IO.
  Owns Palette, ColorPack, TextObject, GridObject, Action, RenderTarget, parser AST, validation.

pal-render:
  ANSI rendering, RenderBuffer, batching, clear/restore_last_pal_drawn, fallback rendering.
  No wizard logic.

pal-runtime:
  Terminal detection, capability tiers, SessionIdentity, event loop, scheduler, fps cap, stop-on-input.

pal-wizard:
  Root wizard, palette wizard, text/grid/effects editors, cursor mode, numeric fallback, statusline.

pal-cli:
  Thin binary dispatcher using clap.
  No heavy business logic.
```

## Required design decisions

Keep these decisions locked unless the human explicitly changes them:

```text
Language: Rust
Platform direction: Linux-first
Terminal model: ANSI-first
RawUI: not required
Buffer capture: off by default, best effort only
Scrollback clear: never promised
Window model: SessionIdentity, not Windows/VS WindowIdentity
Current-terminal only in v0
Timing semantics: Actions[]
GlobalRefreshTimer: scheduler only
Parser v0: frozen simple grammar
Numeric fallback: mandatory for every wizard
```

## Parser v0 contract

Only implement these active token families for v0:

```text
@abc@              Macro / shortcut, key = [A-Za-z]{1,3}
&name&             Placeholder, key = [A-Za-z0-9]{1,10}, name counts to width
%name%             Placeholder, key = [A-Za-z0-9]{1,10}, name does not count to width
++op++             Operation
++op:arg++         Operation with argument
+%12+              Scope width override, numeric only
```

Do not implement these in v0 unless explicitly requested:

```text
&&abc&&
%%abc%%
+%id+
+c+
&nline&
%nline&
```

Escape rules:

```text
\@ literal @
\& literal &
\% literal %
\+ literal +
\( literal (
\) literal )
\\ literal \
```

Parser scan order:

```text
1. Protect escapes
2. Detect operations
3. Expand macros with depth limit and cycle detection
4. Detect placeholders
5. Detect nearest balanced (...) scope around placeholder
6. Apply numeric width override +%N+
7. Apply overflow/operation policy
8. Restore literals
```

Default overflow is `Clip`.

## Palette and ColorPack rules

Palette has optional FG and optional BG sequences.

Valid:

```text
FG only
BG only
FG + BG
```

Invalid:

```text
neither FG nor BG
```

No implicit FG -> BG copy in v0.

ColorPack must not be reduced permanently to a trivial wrapper. It may start simple in v0, but the design must preserve:

```text
multiple ColorPacks per TextObject
ColorPackSelectionPolicy: Random | Sequence
interval or range timing
optional reverse/reversal behavior
future interpolation between ColorPacks
```

## Capability tiers

Implement and preserve these tiers:

```text
Full:
  truecolor RGB, stable cursor control, animation allowed

Safe:
  ANSI 256/16 color, animation allowed, conservative clear/write

Static:
  color allowed, no animation

Plain:
  no color, no animation
```

Runtime must support:

```text
max_fps
animation_enabled
force_tier
probe_cursor_control
numeric_fallback_always
```

## Performance rules

Terminal rendering is mostly IO-bound.

Locked performance principles:

```text
Batch writes.
Prefer one large write per frame.
Minimize cursor movement.
Minimize clears.
Always use FPS cap.
Default representation is SegmentGrid.
Upgrade only when Actions require it.
Once CharGrid is active, keep it until animation ends.
```

## Required KEEP feature registry

When implementing v0, do not delete these concepts. If not implemented yet, keep them in `WORKING_MEMORY.md` as deferred features.

### Core / near-core KEEP

```text
Container system
AnimationProfiles
Full ColorPack selection policy
RunSpec / DurationMode / WaitKey / Next chaining
RenderTarget with anchor/offset/width/height/clear/restore
Wizard Context Stack
Palette Wizard detailed UX
GridSubtrees / Depth layering
Action requirement matrix
```

### Extended KEEP

```text
Grid-in-grid splitting
Temp TextObjects
SplitKey determinism
Spawn same-split-plan behavior
Reassembly / implicit merge
TeleportMerge
MotionPlan
Whole-object move
Subnode-static-but-parent-interacts behavior
Quadtree pairing
Stratified Quadtree rebuild
Quadtree log mutation
Equal-size generator
BSP editor
Voronoi modes
Puzzle grids
Same-size cell effects
Border interaction effects
InfluenceRadius / InfluenceShape
```

### Future / low-commitment hooks

```text
Voronoi border trickle/vortex effects
Ant rays / sunrays
Dirty rect / diff redraw
Grapheme cluster support
Advanced tmux probing
Kitty-specific backend hooks
Optional ratatui UI components
```

## Working memory requirement

Maintain `WORKING_MEMORY.md` at repository root.

Update it after every meaningful change.

The file must contain:

```text
# WORKING_MEMORY.md

## Current goal
Short description of the active task.

## Current architecture state
What crates/modules exist and what they currently do.

## Implemented
Checklist of implemented features.

## Partially implemented
Checklist of incomplete features with exact limitations.

## Deferred but KEEP
Features intentionally not implemented yet but not forgotten.

## Open design questions
Questions that need human decision.

## Known bugs / risks
Specific reproducible bugs, test gaps, terminal quirks.

## Next steps
Small ordered tasks.

## Last changed files
List of relevant files changed in the last task.
```

Working memory rules:

```text
Never mark a feature implemented unless code and basic tests/examples exist.
Use precise status labels: TODO, PARTIAL, DONE, BLOCKED, DEFERRED_KEEP, OBSOLETE.
When removing code or changing behavior, record the feature impact.
When deferring a feature from the plan, add it to Deferred but KEEP.
If the plan and code disagree, update WORKING_MEMORY.md and mention the mismatch.
```

## Required task workflow

For every task:

```text
1. Read this AGENTS.md.
2. Read WORKING_MEMORY.md if it exists.
3. Read the relevant part of palcolor.summary.linux.v1.1.txt.
4. Identify whether the task touches Core, Extended KEEP, Future, or Legacy.
5. Implement the smallest useful increment.
6. Add or update tests where practical.
7. Run cargo fmt.
8. Run cargo check.
9. Run relevant tests.
10. Update WORKING_MEMORY.md.
11. Summarize what changed, what is still missing, and what was deferred.
```

If a command cannot run, record that honestly in the final response and in working memory.

## Testing expectations

Minimum expected tests over time:

```text
pal-core:
  parser token tests
  parser escape tests
  palette validation tests
  ColorPack policy tests
  action requirement metadata tests

pal-render:
  ANSI output snapshot-ish tests
  color fallback tests
  RenderBuffer batching tests
  restore_last_pal_drawn model tests

pal-runtime:
  env-based terminal detection tests
  tier selection tests
  SessionIdentity construction tests

pal-cli:
  clap command smoke tests
```

Prefer deterministic tests. Seed random behavior.

## CLI contract

Initial public commands should move toward:

```text
pal init
pal settings get|set|edit
pal palette list|get|save|delete
pal play <name|json|object>
pal header ...
pal prompt enable|disable|status
pal wizard colors|text|effects|grid
pal debug overlay on|off
pal -l
```

Do not overbuild CLI before core data, parser, renderer, and runtime basics exist.

## Wizard rules

Every wizard must have both:

```text
Cursor mode
Numeric fallback
```

Cursor mode:

```text
Arrow keys
hjkl optional
Space = select/apply
Enter = accept/exit current wizard
Esc = back
Del = delete where applicable
```

Numeric fallback:

```text
1..9, a..z one-char keys
garbage-tolerant input
Enter with input = apply
Enter empty = exit/back depending screen
Esc = back
```

Global naming sanitizer:

```text
max 10 chars
allowed: A-Z a-z 0-9
ignore/remove spaces and special chars
```

## Runtime safety

For animations/previews:

```text
Poll for input per frame when StopOnInput is active.
Stop animation immediately when input is available.
Avoid consuming shell input unless in raw wizard/preview mode.
Always restore terminal state via guard/drop.
Do not leave terminal in raw mode.
```

## Terminal detection hints

Use env hints:

```text
KITTY_WINDOW_ID        => kitty
KONSOLE_VERSION       => Konsole
WEZTERM_EXECUTABLE    => WezTerm
ALACRITTY_WINDOW_ID   => Alacritty
FOOT_VERSION          => foot
VTE_VERSION           => VTE family
TMUX                  => tmux layer
TERM                  => generic capability hint
COLORTERM=truecolor   => RGB support hint
```

Unknown terminals must fall back safely.

## Code quality rules

```text
Use typed errors in library crates with thiserror.
Use anyhow only at app/CLI boundaries.
Keep serialization structs stable and schema-friendly.
Avoid terminal IO in pal-core.
Avoid global mutable state unless isolated behind runtime state.
Prefer explicit enums over strings for internal logic.
Keep examples small and runnable.
```

## Documentation rules

When adding a public concept, update one of:

```text
docs/architecture.md
docs/parser-v0.md
docs/runtime.md
docs/wizards.md
WORKING_MEMORY.md
```

Documentation must distinguish:

```text
Implemented
Planned / KEEP
Future
Obsolete
```

## Final response expectation for Codex

After each coding task, report:

```text
Changed:
- files and purpose

Implemented:
- features completed

Still missing:
- partial/deferred items

Validation:
- commands run and results

Working memory:
- confirm updated or explain why not
```

Do not claim success if `cargo check`, tests, or file writes failed.
