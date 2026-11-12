param([string]$Action='build',[switch]$Release)
$ErrorActionPreference='Stop'
$projectRoot=Split-Path -Parent $PSScriptRoot
$manifest=Get-Content -LiteralPath "$PSScriptRoot\assets\search-manifest.json" -Raw | ConvertFrom-Json
foreach($entry in $manifest.PSObject.Properties){
  $actual=(Get-FileHash -LiteralPath (Join-Path $projectRoot $entry.Name) -Algorithm SHA256).Hash.ToLowerInvariant()
  if($actual -ne $entry.Value){throw "Native search bundle/source mismatch: $($entry.Name). Regenerate the bundled worker before building."}
}
$vcRoot='C:\Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.51.36231'
$sdk=Join-Path $projectRoot 'output\toolchain\microsoft.windows.sdk.cpp\c'
$sdkLib=Join-Path $projectRoot 'output\toolchain\microsoft.windows.sdk.cpp.x64\c'
$env:PATH="$vcRoot\bin\Hostx64\x64;$sdk\bin\10.0.26100.0\x64;"+$env:PATH
$env:INCLUDE="$(Join-Path $projectRoot 'output\toolchain\xwin-sdk\crt\include');$sdk\Include\10.0.26100.0\ucrt;$sdk\Include\10.0.26100.0\shared;$sdk\Include\10.0.26100.0\um"
$env:LIB="$vcRoot\lib\onecore\x64;$sdkLib\um\x64;$sdkLib\ucrt\x64"
$env:RUSTUP_TOOLCHAIN='stable-x86_64-pc-windows-msvc'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER="$vcRoot\bin\Hostx64\x64\link.exe"
$env:CC="$vcRoot\bin\Hostx64\x64\cl.exe"
$env:RUSTFLAGS='-C target-feature=+crt-static'
$env:CARGO_BUILD_JOBS='4'
$cargoArgs=@($Action,'--locked','--manifest-path',"$PSScriptRoot\Cargo.toml",'--target','x86_64-pc-windows-msvc')
if($Release){$cargoArgs+='--release'}
if($Action -eq 'test'){$cargoArgs+='--lib'}
& cargo @cargoArgs
if($LASTEXITCODE -ne 0){throw "Native core $Action failed: $LASTEXITCODE"}
