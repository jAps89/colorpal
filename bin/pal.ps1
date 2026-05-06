param(
  [Parameter(ValueFromRemainingArguments = $true)]
  [string[]]$ArgsRest
)

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RootDir = Split-Path -Parent $ScriptDir
$Project = Join-Path $RootDir "src/PalCore/PalCore.csproj"

if (-not (Test-Path $Project)) {
  Write-Error "pal: C# engine project not found at $Project"
  exit 1
}

if (-not $ArgsRest -or $ArgsRest.Count -eq 0) {
  $ArgsRest = @("frame")
}

if ($env:PAL_TIER) {
  dotnet run --project $Project -- @ArgsRest --tier $env:PAL_TIER
} else {
  dotnet run --project $Project -- @ArgsRest
}
