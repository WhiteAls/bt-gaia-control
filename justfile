# SPDX-License-Identifier: MIT

set windows-shell := ["powershell.exe", "-NoProfile", "-Command"]

# Release version comes from git tags; override via `just installer <ver>`.
default_version := `$v = (git describe --tags --always --dirty 2>$null); if ($v) { $v.Trim().TrimStart("v") } else { "0.0.0-dev" }`

default:
    @just --list

# Verify local toolchain and fetch locked crates
setup:
    rustup component add rustfmt clippy
    cargo fetch --locked

# Format Rust sources (max_width = 88 via rustfmt.toml)
fmt:
    cargo fmt

# Check formatting without modifying files
fmt-check:
    cargo fmt --check

# Run Clippy for debug, tests, and release builds
lint:
    cargo clippy --all-targets --locked -- -D warnings
    cargo clippy --release --locked -- -D warnings

# Run all unit and egui_kittest UI tests
test:
    cargo test --locked

# Check compilation without running tests (used for MSRV)
msrv-check:
    cargo check --locked

# Run the full local verification suite (matches CI)
check: fmt-check lint test

# Build optimized Windows release binary
build version=default_version:
    $env:APP_VERSION = "{{version}}"; cargo build --release --locked

# Launch the release app
run:
    cargo run --release

# Launch debug build in offline demo mode (no headphones required)
demo lang="en" theme="system":
    cargo run -- --demo --lang {{lang}} --theme {{theme}}

# Render dark (EN) and light (RU) tab screenshots via debug build
screenshots dir="dist/screenshots":
    cargo build
    ./target/debug/bt-gaia-control.exe --screenshot "{{dir}}/dark-en" --theme dark --lang en
    ./target/debug/bt-gaia-control.exe --screenshot "{{dir}}/light-ru" --theme light --lang ru

# Windows CI runners omit NSIS and run elevated with choco; desktops use winget.
_ensure-nsis:
    $ErrorActionPreference = "Stop"; \
    $paths = @( \
        "$env:ProgramFiles\NSIS\makensis.exe", \
        "${env:ProgramFiles(x86)}\NSIS\makensis.exe", \
        "$env:LOCALAPPDATA\Programs\NSIS\makensis.exe" \
    ); \
    $found = (Get-Command makensis -ErrorAction SilentlyContinue) -or \
        ($paths | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1); \
    if (-not $found) { \
        $id = [Security.Principal.WindowsIdentity]::GetCurrent(); \
        $admin = ([Security.Principal.WindowsPrincipal]$id).IsInRole( \
            [Security.Principal.WindowsBuiltInRole]::Administrator \
        ); \
        if ($admin -and (Get-Command choco -ErrorAction SilentlyContinue)) { \
            choco install nsis -y --no-progress; \
            if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE } \
        } elseif (Get-Command winget -ErrorAction SilentlyContinue) { \
            winget install --id NSIS.NSIS -e \
                --accept-package-agreements --accept-source-agreements; \
            if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE } \
        } else { \
            throw "makensis not found; install NSIS manually" \
        } \
    }

# Build Windows NSIS installer into dist/ (auto-installs NSIS if missing)
installer version=default_version: _ensure-nsis (build version)
    $ErrorActionPreference = "Stop"; \
    if (-not (Test-Path dist)) { New-Item -ItemType Directory dist | Out-Null }; \
    $c = Get-Command makensis -ErrorAction SilentlyContinue; \
    $paths = @( \
        "$env:ProgramFiles\NSIS\makensis.exe", \
        "${env:ProgramFiles(x86)}\NSIS\makensis.exe", \
        "$env:LOCALAPPDATA\Programs\NSIS\makensis.exe" \
    ); \
    $nsis = if ($c) { $c.Source } else { \
        $paths | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1 \
    }; \
    if (-not $nsis) { throw "makensis.exe not found after NSIS setup" }; \
    & $nsis "/DAPP_VERSION={{version}}" installer/bt-gaia-control.nsi

# Uses .NET SHA256 instead of Get-FileHash because pwsh alters PSModulePath for
# child Windows PowerShell 5.1 processes, breaking Microsoft.PowerShell.Utility.

# Package portable exe, NSIS installer, and SHA256SUMS into dist/
package version=default_version: (installer version)
    Copy-Item "target\release\bt-gaia-control.exe" \
        "dist\bt-gaia-control-{{version}}-windows-x64.exe"
    $ErrorActionPreference = "Stop"; \
    $sha = [System.Security.Cryptography.SHA256]::Create(); \
    try { \
        Get-ChildItem dist\*.exe | Sort-Object Name | ForEach-Object { \
            $s = [System.IO.File]::OpenRead($_.FullName); \
            try { \
                $bytes = $sha.ComputeHash($s); \
                $h = ([BitConverter]::ToString($bytes) -replace "-", ""); \
                "$($h.ToLowerInvariant())  $($_.Name)" \
            } finally { $s.Dispose() } \
        } | Set-Content -Encoding ascii dist\SHA256SUMS.txt \
    } finally { $sha.Dispose() }

# Remove build and packaging artifacts
clean:
    cargo clean
    if (Test-Path dist) { Remove-Item -Recurse -Force dist }
