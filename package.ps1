# Prepares the files of a release, in target: .\package.ps1
# Builds from scratch in its own folder, without personal paths inside the programs, and adds the licences of the libraries.
$ErrorActionPreference = "Stop"
$sep = [char]0x1f
# this variable replaces .cargo\config.toml, so crt-static has to be repeated
$env:CARGO_ENCODED_RUSTFLAGS = "-Ctarget-feature=+crt-static$sep--remap-path-prefix=$env:USERPROFILE=~$sep--remap-path-prefix=$PSScriptRoot=."
cargo build --release --locked --manifest-path "$PSScriptRoot\Cargo.toml" --target-dir "$PSScriptRoot\target\package"
if ($LASTEXITCODE) { exit 1 }

$out = "$PSScriptRoot\target\package\RustyHub"
if (Test-Path $out) { Remove-Item $out -Recurse }
& "$PSScriptRoot\build.ps1" $out "package\release"

$meta = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc --manifest-path "$PSScriptRoot\Cargo.toml" | ConvertFrom-Json
$mit = (Get-Content "$PSScriptRoot\LICENSE" -Raw -Encoding UTF8) -replace "(?s)^.*?(?=Permission is hereby)"
$licences = foreach ($p in $meta.packages | Where-Object source | Sort-Object name, version) {
    "=" * 80; "$($p.name) $($p.version) - $($p.license)"; $p.repository; ""
    $texts = Get-ChildItem (Split-Path $p.manifest_path) -File | Where-Object Name -match "^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)" | ForEach-Object { Get-Content $_.FullName -Raw -Encoding UTF8 }
    # some libraries declare the MIT licence without including its text
    if ($texts) { $texts } elseif ($p.license -match "MIT") { "Copyright (c) $(if ($p.authors) { $p.authors -join ", " } else { "$($p.name) contributors" })"; ""; $mit }
}
# the .exe can also be downloaded alone, with this file next to it: it holds the fonts' licences too
$fonts = Get-ChildItem "$PSScriptRoot\rustyhub\resources\*-OFL.txt" | ForEach-Object { "=" * 80; $_.BaseName -replace "-OFL", " font"; ""; Get-Content $_.FullName -Raw -Encoding UTF8 }
$own = Get-Content "$PSScriptRoot\LICENSE" -Raw -Encoding UTF8
[IO.File]::WriteAllLines("$out\THIRD-PARTY-LICENSES.txt", [string[]](@("RustyHub", "", $own) + $fonts + $licences))

# final check: no Microsoft files to install separately, and no name of whoever built it
foreach ($f in Get-ChildItem $out -Recurse -Filter *.exe) {
    $t = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($f.FullName))
    if ($t.IndexOf("VCRUNTIME140", [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$($f.Name) needs VCRUNTIME140.dll" }
    if ($t.IndexOf("Users\$env:USERNAME", [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$($f.Name) contains the path of your user folder" }
}
$version = ($meta.packages | Where-Object name -eq rustyhub).version
$zip = "$PSScriptRoot\target\RustyHub-$version-x86_64-pc-windows-msvc.zip"
Compress-Archive $out $zip -Force
# "x86-64", with the hyphen, on purpose: RustyHub skips files with that name when it updates itself, and takes the zip
$exe = "$PSScriptRoot\target\RustyHub-x86-64.exe"
Copy-Item "$out\rustyhub.exe" $exe
# the same program: with "Setup" in its name it installs itself
$setup = "$PSScriptRoot\target\RustyHub-Setup.exe"
Copy-Item $exe $setup
Copy-Item "$out\THIRD-PARTY-LICENSES.txt" "$PSScriptRoot\target"
foreach ($f in $zip, $exe, $setup) {
    $hash = (Get-FileHash $f).Hash.ToLower()
    [IO.File]::WriteAllText("$f.sha256", "$hash  $(Split-Path $f -Leaf)`n")
    "Ready: $f"; "SHA-256: $hash"
}
