# Prepara la cartella pronta all'uso: .\assembla.ps1 [cartella]
param([string]$Dove = "$PSScriptRoot\..\RustyHub", [string]$Profilo = "release")
$ErrorActionPreference = "Stop"
$exe = "$PSScriptRoot\target\$Profilo"
$mod = @(Get-ChildItem "$PSScriptRoot\mod" -Directory -ErrorAction SilentlyContinue | Where-Object { Test-Path "$($_.FullName)\mod.toml" } | ForEach-Object Name)
New-Item -ItemType Directory -Force $Dove | Out-Null
# con RustyHub aperto si aggiornerebbe solo una parte dei programmi: si aspetta che finisca di chiudersi
$qui = (Resolve-Path $Dove).Path
for ($i = 0; Get-Process (@("rustyhub") + $mod) -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$qui\*" }; $i++) {
    if ($i -eq 0) { Write-Host "Aspetto che RustyHub si chiuda..." }
    if ($i -ge 40) { Write-Host "RustyHub e' ancora aperto: non ho aggiornato nulla. Tasto destro sulla sua icona, 'Esci e spegni tutte le mod', poi riprova." -ForegroundColor Yellow; exit 1 }
    Start-Sleep -Milliseconds 500
}
Copy-Item "$exe\rustyhub.exe" $Dove
Copy-Item "$PSScriptRoot\LICENSE" $Dove
Copy-Item "$PSScriptRoot\rustyhub\risorse\*-OFL.txt" $Dove
foreach ($m in $mod) {
    New-Item -ItemType Directory -Force "$Dove\mod\$m" | Out-Null
    Copy-Item "$exe\$m.exe", "$PSScriptRoot\mod\$m\mod.toml", "$PSScriptRoot\mod\$m\icona.svg" "$Dove\mod\$m"
    Copy-Item "$PSScriptRoot\mod\$m\LICENZA*" "$Dove\mod\$m"
}
# Le foto dei dispositivi: la mod MIDI le cerca nella sua cartella; se mancano disegna una piastra
if ($mod -contains "midi") {
    New-Item -ItemType Directory -Force "$Dove\mod\midi\dispositivi" | Out-Null
    Copy-Item "$PSScriptRoot\mod\midi\dispositivi\*.png" "$Dove\mod\midi\dispositivi"
}
Write-Host "RustyHub aggiornato." -ForegroundColor Green
