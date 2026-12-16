$ErrorActionPreference = 'Stop'
$metadata = cargo metadata --locked --format-version 1 --manifest-path "$PSScriptRoot/../src-tauri/Cargo.toml" | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
$crate = $metadata.packages | Where-Object name -eq deskband11lib
$arch = if ($env:CARGO_CFG_TARGET_ARCH -eq 'aarch64' -or $env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
Copy-Item -LiteralPath (Join-Path (Split-Path $crate.manifest_path) "bin/win-$arch/deskband11lib.dll") -Destination "$PSScriptRoot/../src-tauri/deskband11lib.dll"
