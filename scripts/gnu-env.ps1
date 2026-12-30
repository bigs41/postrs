# Prepends Rust's bundled MinGW (dlltool, gcc, ld) to PATH for x86_64-pc-windows-gnu.
$Toolchain = "stable-x86_64-pc-windows-gnu"
$Bin = Join-Path $env:USERPROFILE ".rustup\toolchains\$Toolchain\lib\rustlib\x86_64-pc-windows-gnu\bin"
$SelfContained = Join-Path $Bin "self-contained"

if (-not (Test-Path (Join-Path $SelfContained "dlltool.exe"))) {
    Write-Error "GNU toolchain not found. Run: rustup toolchain install stable-x86_64-pc-windows-gnu"
    exit 1
}

$env:PATH = "$SelfContained;$Bin;$env:PATH"
Write-Host "PATH updated for $Toolchain (dlltool + mingw gcc)"