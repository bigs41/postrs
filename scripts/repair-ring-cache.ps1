# Re-download the `ring` crate when pregenerated *.o files are missing (LNK1181 / antivirus).
$Registry = Join-Path $env:USERPROFILE ".cargo\registry\src\index.crates.io-1949cf8c6b5b557f"
$RingDir = Join-Path $Registry "ring-0.17.14"
$Required = Join-Path $RingDir "pregenerated\sha256-x86_64-nasm.o"

if (Test-Path $Required) {
    Write-Host "ring cache looks OK: $Required"
    exit 0
}

Write-Host "Missing ring object file(s). Removing cached ring 0.17.14..."
if (Test-Path $RingDir) {
    Remove-Item -Recurse -Force $RingDir
}

Set-Location $PSScriptRoot\..
# Force re-extract of registry sources
cargo build -p postrs-auth 2>&1 | Out-Host

if (Test-Path $Required) {
    Write-Host "Re-fetch OK."
} else {
    Write-Warning @"
Still missing: $Required
Add an exclusion for $Registry in Windows Security / your antivirus, then run this script again.
"@
    exit 1
}