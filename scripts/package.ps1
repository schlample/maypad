# Build a portable zip: dist\MyPad-<version>-x64.zip
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    $stage = Join-Path $root "dist\MyPad"
    Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $stage | Out-Null
    Copy-Item target\release\mypad.exe, vendor\scintilla\Scintilla.dll, README.md $stage
    Copy-Item vendor\scintilla\LICENSE.txt (Join-Path $stage "Scintilla-LICENSE.txt")
    $zip = Join-Path $root "dist\MyPad-$version-x64.zip"
    Remove-Item $zip -ErrorAction SilentlyContinue
    Compress-Archive -Path "$stage\*" -DestinationPath $zip
    Get-Item $zip | Select-Object FullName, Length
} finally {
    Pop-Location
}
