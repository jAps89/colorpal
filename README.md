# pal (C# prototype)

This repository now uses a C# engine implementation for the `pal` architecture in `pal.summary.full.v7`.

## Implemented

- Engine-first `palcore` CLI in C# (`src/PalCore`)
- Execution modes:
  - `frame`: render one prompt-safe frame
  - `play`: animation in alt screen (`q`/`Esc` to exit)
  - `render`: same as frame but explicit raw mode
  - `info`: print engine capabilities
- Deterministic output with `--seed` + `--frame`
- Tier-aware rendering (`full`, `safe`, `static`, `plain`)
- Requirement-driven representation selection
- Recursive split-grid renderer and batched ANSI frame generation
- Thin wrappers for Bash and PowerShell

## Run

```bash
# direct
 dotnet run --project src/PalCore/PalCore.csproj -- frame --message "hello"

# wrapper
bin/pal frame --message "hello from bash"
```

PowerShell:

```powershell
./bin/pal.ps1 frame --message "hello from pwsh"
```

## Prompt usage

Bash:

```bash
pal_prompt_frame() {
  /path/to/repo/bin/pal frame --rows 6 --cols 80 --message "pal"
}
PROMPT_COMMAND="pal_prompt_frame; $PROMPT_COMMAND"
```

PowerShell:

```powershell
function prompt {
  & /path/to/repo/bin/pal.ps1 frame --rows 6 --cols 80 --message "pal"
  "PS $(Get-Location)> "
}
```

Designed to be ANSI-first for Konsole, Kitty, and PowerShell-hosted terminals.
