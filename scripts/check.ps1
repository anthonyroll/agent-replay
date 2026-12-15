[CmdletBinding(DefaultParameterSetName = 'Tests')]
param(
    [Parameter(ParameterSetName = 'Tests')][switch]$Ui,
    [Parameter(ParameterSetName = 'E2e')][switch]$E2e,
    [Parameter(ParameterSetName = 'Demo')][switch]$Demo
)

$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $commands = @(
        'set -eu'
        'export CARGO_TARGET_DIR="$HOME/.cache/agent-replay/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=6'
    )
    if ($E2e) {
        $commands += 'cargo test --locked --quiet ui::sessions::interaction::'
    } elseif (-not $Demo) {
        & "$PSScriptRoot/check-docs.ps1"
        $commands += @(
            'cargo fmt --check'
            'cargo check --locked'
            'cargo test --locked --quiet'
            'cargo clippy --locked --all-targets -- -D warnings'
        )
    }
    if ($Ui -or $Demo) {
        $commands += @(
            'trial=$(mktemp -d)'
            'export XDG_CONFIG_HOME="$trial/config" XDG_CACHE_HOME="$trial" MESA_SHADER_CACHE_DIR="$trial/mesa"'
        )
    }
    if ($Ui) {
        $commands += @(
            'cargo test --locked ui::measurement::clear_during_refresh -- --ignored --nocapture'
            'cargo test --locked ui::measurement::measure_home -- --ignored --nocapture'
        )
    }
    if ($Demo) {
        $commands += 'cargo run --locked -- --copilot tests/fixtures/copilot --otel tests/fixtures/copilot/otel.jsonl --codex tests/fixtures/codex --codex tests/fixtures/codex/exec.jsonl'
    }
    wsl.exe -d Ubuntu-24.04 --exec bash -lc ($commands -join ' && ')
    if ($LASTEXITCODE -ne 0) { throw "Échec sous WSL (code $LASTEXITCODE)." }
} finally {
    Pop-Location
}
