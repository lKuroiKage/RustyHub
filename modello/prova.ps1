# Compila la mod e la mette in RustyHub: .\prova.ps1
# Con -Zip prepara invece il file da pubblicare su GitHub.
param([switch]$Zip)
$ErrorActionPreference = "Stop"
$toml = Get-Content "$PSScriptRoot\mod.toml" -Raw -Encoding UTF8
function Leggi($nome) { if ($toml -match "(?m)^$nome\s*=\s*`"([^`"]*)`"") { $Matches[1] } else { throw "In mod.toml manca $nome" } }
$id = Leggi id

# senza questa riga il tuo nome utente resterebbe scritto dentro il programma
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~"
cargo build --release --manifest-path "$PSScriptRoot\Cargo.toml" --target-dir "$PSScriptRoot\target"
if ($LASTEXITCODE) { exit 1 }
$file = "$PSScriptRoot\target\release\$(Leggi programma)", "$PSScriptRoot\mod.toml", "$PSScriptRoot\$(Leggi icona)"

if ($Zip) {
    $z = "$PSScriptRoot\$id-$(Leggi versione).zip"
    Compress-Archive $file $z -Force
    "Pronto: $z"
} else {
    $dati = if ($env:RUSTYHUB_DATI) { $env:RUSTYHUB_DATI } else { "$env:APPDATA\RustyHub" }
    $dove = "$dati\mod\$id"
    New-Item -ItemType Directory -Force $dove | Out-Null
    try { Copy-Item $file $dove } catch { throw "Non riesco a copiare: spegni la mod in RustyHub e riprova." }
    "Copiata in $dove. In RustyHub: +, Rileggi, spuntala e premi Applica."
}
