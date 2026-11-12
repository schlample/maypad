param([ValidateSet('preview-check','search-check','app')][string]$Target='preview-check')
$ErrorActionPreference='Stop'
$projectRoot=Split-Path -Parent $PSScriptRoot
$vcRoot='C:\Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.51.36231'
$sdk=Join-Path $projectRoot 'output\toolchain\microsoft.windows.sdk.cpp\c'
$sdkLib=Join-Path $projectRoot 'output\toolchain\microsoft.windows.sdk.cpp.x64\c'
$env:PATH="$vcRoot\bin\Hostx64\x64;$sdk\bin\10.0.26100.0\x64;"+$env:PATH
$env:INCLUDE="$(Join-Path $projectRoot 'output\toolchain\xwin-sdk\crt\include');$sdk\Include\10.0.26100.0\ucrt;$sdk\Include\10.0.26100.0\shared;$sdk\Include\10.0.26100.0\um"
$env:LIB="$vcRoot\lib\onecore\x64;$sdkLib\um\x64;$sdkLib\ucrt\x64"
Copy-Item -LiteralPath "$PSScriptRoot\target\x86_64-pc-windows-msvc\release\mypad_core.dll","$PSScriptRoot\target\x86_64-pc-windows-msvc\release\mypad_search.exe" -Destination "$PSScriptRoot\bin"
$source=if($Target -eq 'preview-check'){'tests\preview_check.cpp'}elseif($Target -eq 'search-check'){'tests\search_controller_check.cpp'}else{'ui\main.cpp'}
$name=if($Target -eq 'preview-check'){'preview_check'}elseif($Target -eq 'search-check'){'search_controller_check'}else{'mypad'}
Push-Location $PSScriptRoot
try{
    $resourceArgs=@()
    if($Target -eq 'app'){
        & "$sdk\bin\10.0.26100.0\x64\rc.exe" /nologo /fo bin\version.res ui\version.rc
        if($LASTEXITCODE -ne 0){throw "Native resources failed: $LASTEXITCODE"}
        $resourceArgs=@('bin\version.res','/link','/MANIFEST:EMBED','/MANIFESTINPUT:ui\app.manifest')
    }else{$resourceArgs=@('/link','/MANIFEST:EMBED')}
    & "$vcRoot\bin\Hostx64\x64\cl.exe" /nologo /O2 /MT /W4 /EHsc /std:c++17 /utf-8 /DUNICODE /D_UNICODE /DNOMINMAX $source "/Fobin\$name.obj" "/Febin\$name.exe" @resourceArgs /SUBSYSTEM:WINDOWS user32.lib gdi32.lib comctl32.lib shell32.lib ole32.lib oleaut32.lib uuid.lib comdlg32.lib imm32.lib dwmapi.lib advapi32.lib winhttp.lib crypt32.lib psapi.lib
    if($LASTEXITCODE -ne 0){throw "Native UI build failed: $LASTEXITCODE"}
}finally{Pop-Location}
