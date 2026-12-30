# Prepares the ready-to-use folder: .\build.ps1 [folder]
param([string]$Target = "$PSScriptRoot\..\RustyHub", [string]$BuildDir = "release")
$ErrorActionPreference = "Stop"
$exe = "$PSScriptRoot\target\$BuildDir"
$mods = @(Get-ChildItem "$PSScriptRoot\mod" -Directory -ErrorAction SilentlyContinue | Where-Object { Test-Path "$($_.FullName)\mod.toml" } | ForEach-Object Name)
New-Item -ItemType Directory -Force $Target | Out-Null
# with RustyHub open only some of the programs would be updated: wait until it has closed
$here = (Resolve-Path $Target).Path
for ($i = 0; Get-Process (@("rustyhub") + $mods) -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$here\*" }; $i++) {
    if ($i -eq 0) { Write-Host "Waiting for RustyHub to close..." }
    if ($i -ge 40) { Write-Host "RustyHub is still open: nothing was updated. Right-click its icon, choose 'Quit and turn off all mods', then try again." -ForegroundColor Yellow; exit 1 }
    Start-Sleep -Milliseconds 500
}
Copy-Item "$exe\rustyhub.exe" $Target
Copy-Item "$PSScriptRoot\LICENSE" $Target
Copy-Item "$PSScriptRoot\rustyhub\resources\*-OFL.txt" $Target
foreach ($m in $mods) {
    $from = "$PSScriptRoot\mod\$m"; $to = "$Target\mod\$m"
    New-Item -ItemType Directory -Force $to | Out-Null
    Copy-Item "$exe\$m.exe", "$from\mod.toml", "$from\*.svg", "$from\LICEN*" $to
    # pictures of the devices drawn by the MIDI mod
    if (Test-Path "$from\dispositivi") {
        New-Item -ItemType Directory -Force "$to\dispositivi" | Out-Null
        Copy-Item "$from\dispositivi\*.png" "$to\dispositivi"
    }
}
Write-Host "RustyHub is up to date." -ForegroundColor Green
