param([string]$Destination='output/releases/native-0.2.0-candidate')
$ErrorActionPreference='Stop'
$projectRoot=Split-Path -Parent $PSScriptRoot
$outputPath=[IO.Path]::GetFullPath((Join-Path $projectRoot $Destination))
if(-not $outputPath.StartsWith(($projectRoot+'\'),[StringComparison]::OrdinalIgnoreCase)){throw 'Candidate output must stay inside this workspace'}
New-Item -ItemType Directory -Path $outputPath -Force | Out-Null
$env:PYTHONUTF8='1'
& 'C:\Users\Administrator\AppData\Local\Programs\Python\Python312\python.exe' "$PSScriptRoot\tests\package_notices.py"
if($LASTEXITCODE -ne 0){throw 'Dependency notices could not be generated'}
$nsis=Join-Path $projectRoot 'src-tauri\target\.tauri\NSIS\Bin\makensis.exe'
$installer=Join-Path $outputPath 'MyPad_0.2.0_x64-native-setup.exe'
& $nsis /V3 "/DSOURCE=$PSScriptRoot\bin" "/DOUTFILE=$installer" "$PSScriptRoot\installer.nsi"
if($LASTEXITCODE -ne 0){throw "Native installer failed: $LASTEXITCODE"}
$files=@('mypad.exe','mypad_core.dll','mypad_search.exe','Scintilla.dll','THIRD-PARTY-NOTICES.txt') | ForEach-Object {Join-Path $PSScriptRoot "bin\$_"}
Compress-Archive -LiteralPath $files -DestinationPath (Join-Path $outputPath 'MyPad_0.2.0_x64-native-portable.zip') -Force
$manifest=[ordered]@{version='0.2.0';state='candidate_not_overall_accepted';architecture='native_win32_scintilla_rust_sqlite_richedit';webview_required=$false;email_sent=$false;files=@()}
foreach($file in @($files)+@($installer,(Join-Path $outputPath 'MyPad_0.2.0_x64-native-portable.zip'))){$item=Get-Item -LiteralPath $file;$manifest.files+=@{name=$item.Name;bytes=$item.Length;sha256=(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()}}
$manifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $outputPath 'manifest.json') -Encoding utf8
Write-Output (Join-Path $outputPath 'manifest.json')
