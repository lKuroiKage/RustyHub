# Builds the mod and puts it in RustyHub: .\try.ps1
# With -Zip it prepares the file to publish on GitHub instead.
param([switch]$Zip)
$ErrorActionPreference = "Stop"
$toml = Get-Content "$PSScriptRoot\mod.toml" -Raw -Encoding UTF8
function Read-Key($name) { if ($toml -match "(?m)^$name\s*=\s*`"([^`"]*)`"") { $Matches[1] } else { throw "mod.toml has no $name" } }
$id = Read-Key id

# without this line your user name would stay written inside the program
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~"
cargo build --release --manifest-path "$PSScriptRoot\Cargo.toml" --target-dir "$PSScriptRoot\target"
if ($LASTEXITCODE) { exit 1 }
$files = "$PSScriptRoot\target\release\$(Read-Key program)", "$PSScriptRoot\mod.toml", "$PSScriptRoot\$(Read-Key icon)"

if ($Zip) {
    $z = "$PSScriptRoot\$id-$(Read-Key version).zip"
    Compress-Archive $files $z -Force
    "Ready: $z"
} else {
    $data = if ($env:RUSTYHUB_DATA) { $env:RUSTYHUB_DATA } else { "$env:APPDATA\RustyHub" }
    $target = "$data\mod\$id"
    New-Item -ItemType Directory -Force $target | Out-Null
    try { Copy-Item $files $target } catch { throw "Can't copy the files: turn the mod off in RustyHub and try again." }
    "Copied to $target. In RustyHub: +, Refresh, tick it and press Apply."
}
