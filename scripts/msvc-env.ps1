# Load MSVC + Windows SDK environment (INCLUDE, LIB, link.exe on PATH).
$Vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $Vswhere)) {
    Write-Error "vswhere not found. Install Visual Studio Build Tools with C++ workload."
    exit 1
}

$InstallPath = & $Vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $InstallPath) {
    Write-Error "No VC tools installation found."
    exit 1
}

$Vcvars = Join-Path $InstallPath "VC\Auxiliary\Build\vcvars64.bat"
if (-not (Test-Path $Vcvars)) {
    Write-Error "vcvars64.bat not found at $Vcvars"
    exit 1
}

cmd /c "`"$Vcvars`" && set" | ForEach-Object {
    if ($_ -match '^([^=]+)=(.*)$') {
        [System.Environment]::SetEnvironmentVariable($matches[1], $matches[2])
    }
}
Write-Host "MSVC environment loaded from: $InstallPath"