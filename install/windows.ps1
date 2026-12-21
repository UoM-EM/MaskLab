# Builds MaskLab for Windows and installs it for the current user, with a
# Start Menu shortcut. Settings and autosaves (in %APPDATA%\MaskLab) and your
# project files are never touched.
#
# Usage (from the MaskLab folder, in PowerShell):
#   powershell -ExecutionPolicy Bypass -File .\install\windows.ps1            # build + install
#   powershell -ExecutionPolicy Bypass -File .\install\windows.ps1 -Desktop   # also add a desktop shortcut
#   powershell -ExecutionPolicy Bypass -File .\install\windows.ps1 -Local     # build only
# Or double-click install\windows.bat.
param(
    [switch]$Desktop,
    [switch]$Local
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot   # the MaskLab folder
Set-Location -Path $root

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host "Rust is not installed." -ForegroundColor Yellow
    Write-Host "Download and run rustup-init.exe from https://rustup.rs (accept the Visual Studio C++ Build Tools it offers),"
    Write-Host "then open a NEW PowerShell window and run this script again."
    exit 1
}

cargo build --release
if ($LASTEXITCODE -ne 0) { Write-Host "Build failed." -ForegroundColor Red; exit 1 }
$exe = Join-Path $root "target\release\masklab.exe"

if ($Local) {
    Write-Host ""
    Write-Host "Built $exe (not installed)." -ForegroundColor Green
    exit 0
}

if (Get-Process -Name masklab -ErrorAction SilentlyContinue) {
    Write-Host ""
    Write-Host "MaskLab is still running. Save your work, close it, then run this script again." -ForegroundColor Yellow
    Write-Host "(The new version is already built; installing only takes a moment.)"
    exit 1
}

$dest = Join-Path $env:LOCALAPPDATA "Programs\MaskLab"
New-Item -ItemType Directory -Force -Path $dest | Out-Null
Copy-Item $exe (Join-Path $dest "MaskLab.exe") -Force
Copy-Item (Join-Path $root "assets\icons\MaskLab.ico") (Join-Path $dest "MaskLab.ico") -Force
$target = Join-Path $dest "MaskLab.exe"

$shell = New-Object -ComObject WScript.Shell
function New-Shortcut($path) {
    $s = $shell.CreateShortcut($path)
    $s.TargetPath = $target
    $s.WorkingDirectory = $dest
    $s.IconLocation = (Join-Path $dest "MaskLab.ico")
    $s.Description = "MaskLab lithography layout editor"
    $s.Save()
}
$startMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\MaskLab.lnk"
New-Shortcut $startMenu
if ($Desktop) {
    New-Shortcut (Join-Path ([Environment]::GetFolderPath("Desktop")) "MaskLab.lnk")
}

Write-Host ""
Write-Host "Installed MaskLab into $dest" -ForegroundColor Green
Write-Host "Start it from the Start Menu (search for MaskLab)."
