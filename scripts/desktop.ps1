param([Parameter(ValueFromRemainingArguments=$true)][string[]]$CargoArguments)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$vcRoot = 'C:\Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.51.36231'
$sdk = Join-Path $projectRoot 'output\toolchain\microsoft.windows.sdk.cpp\c'
$sdkLib = Join-Path $projectRoot 'output\toolchain\microsoft.windows.sdk.cpp.x64\c'
$vcHeaders = Join-Path $projectRoot 'output\toolchain\xwin-sdk\crt\include'
$env:PATH = "$vcRoot\bin\Hostx64\x64;$sdk\bin\10.0.26100.0\x64;" + $env:PATH
$env:INCLUDE = "$vcHeaders;$sdk\Include\10.0.26100.0\ucrt;$sdk\Include\10.0.26100.0\shared;$sdk\Include\10.0.26100.0\um;$sdk\Include\10.0.26100.0\winrt"
$env:LIB = "$vcRoot\lib\onecore\x64;$sdkLib\um\x64;$sdkLib\ucrt\x64"
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-msvc'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = "$vcRoot\bin\Hostx64\x64\link.exe"
$env:CC = "$vcRoot\bin\Hostx64\x64\cl.exe"
$env:RC = "$sdk\bin\10.0.26100.0\x64\rc.exe"
$env:CARGO_BUILD_JOBS = '4'
Push-Location $projectRoot
try {
  if (!$CargoArguments.Count) { $CargoArguments = @('check','--manifest-path','src-tauri/Cargo.toml','--target','x86_64-pc-windows-msvc') }
  if ($CargoArguments[0] -eq 'tauri') { $tauriArguments = $CargoArguments | Select-Object -Skip 1; & npx tauri @tauriArguments }
  else { & cargo @CargoArguments }
  if ($LASTEXITCODE -ne 0) { throw "Cargo failed with exit code $LASTEXITCODE" }
} finally { Pop-Location }
