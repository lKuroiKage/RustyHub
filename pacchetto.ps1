# Prepara il file .zip da pubblicare: .\pacchetto.ps1
# Compila da capo in una cartella sua, senza percorsi personali dentro i programmi, e aggiunge le licenze dei componenti.
$ErrorActionPreference = "Stop"
$sep = [char]0x1f
# questa variabile sostituisce .cargo\config.toml: crt-static va ripetuto
$env:CARGO_ENCODED_RUSTFLAGS = "-Ctarget-feature=+crt-static$sep--remap-path-prefix=$env:USERPROFILE=~$sep--remap-path-prefix=$PSScriptRoot=."
cargo build --release --locked --manifest-path "$PSScriptRoot\Cargo.toml" --target-dir "$PSScriptRoot\target\pacchetto"
if ($LASTEXITCODE) { exit 1 }

$dove = "$PSScriptRoot\target\pacchetto\RustyHub"
if (Test-Path $dove) { Remove-Item $dove -Recurse }
& "$PSScriptRoot\assembla.ps1" $dove "pacchetto\release"
if (Test-Path "$dove\mod\midi\dispositivi") { Remove-Item "$dove\mod\midi\dispositivi" -Recurse } # foto di Behringer: non si possono ridistribuire

$dati = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc --manifest-path "$PSScriptRoot\Cargo.toml" | ConvertFrom-Json
$mit = (Get-Content "$PSScriptRoot\LICENSE" -Raw -Encoding UTF8) -replace "(?s)^.*?(?=Permission is hereby)"
$licenze = foreach ($p in $dati.packages | Where-Object source | Sort-Object name, version) {
    "=" * 80; "$($p.name) $($p.version) - $($p.license)"; $p.repository; ""
    $testi = Get-ChildItem (Split-Path $p.manifest_path) -File | Where-Object Name -match "^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)" | ForEach-Object { Get-Content $_.FullName -Raw -Encoding UTF8 }
    # alcune librerie dichiarano la licenza MIT senza allegarne il testo
    if ($testi) { $testi } elseif ($p.license -match "MIT") { "Copyright (c) $(if ($p.authors) { $p.authors -join ", " } else { "$($p.name) contributors" })"; ""; $mit }
}
[IO.File]::WriteAllLines("$dove\LICENZE-COMPONENTI.txt", [string[]]$licenze)

# controllo finale: niente file di Microsoft da installare a parte, e nessun nome di chi ha compilato
foreach ($f in Get-ChildItem $dove -Recurse -Filter *.exe) {
    $t = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($f.FullName))
    if ($t.IndexOf("VCRUNTIME140", [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$($f.Name) richiede VCRUNTIME140.dll" }
    if ($t.IndexOf("Users\$env:USERNAME", [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$($f.Name) contiene il percorso della tua cartella utente" }
}
$versione = ($dati.packages | Where-Object name -eq rustyhub).version
$zip = "$PSScriptRoot\target\RustyHub-$versione-x86_64-pc-windows-msvc.zip"
Compress-Archive $dove $zip -Force
"Pronto: $zip"
$impronta = (Get-FileHash $zip).Hash.ToLower()
[IO.File]::WriteAllText("$zip.sha256", "$impronta  $(Split-Path $zip -Leaf)`n")
"SHA-256: $impronta"
