Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!ifndef SOURCE
!error "SOURCE must identify the verified native binary directory"
!endif
!ifndef OUTFILE
!error "OUTFILE must identify the candidate installer"
!endif
Name "MyPad"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\MyPad"
InstallDirRegKey HKCU "Software\mypad\MyPad" ""
ShowInstDetails show
ShowUninstDetails show
VIProductVersion "0.2.0.0"
VIAddVersionKey "ProductName" "MyPad native"
VIAddVersionKey "FileVersion" "0.2.0"
VIAddVersionKey "FileDescription" "MyPad native installer"
VIAddVersionKey "LegalCopyright" "MyPad"
Var TestInstall
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"
Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "MyPad requires 64-bit Windows."
    Abort
  ${EndIf}
  SetRegView 64
  SetShellVarContext current
  StrCpy $TestInstall "0"
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/TEST" $R1
  ${IfNot} ${Errors}
    StrCpy $TestInstall "1"
  ${EndIf}
FunctionEnd
Section "MyPad" Main
  ${If} $TestInstall == "1"
    FileOpen $R0 "$INSTDIR\.mypad-test-install" r
    IfErrors test_denied
    FileRead $R0 $R1
    FileClose $R0
    StrCmp $R1 "mypad-isolated-install-v1" test_allowed test_denied
    test_denied:
      SetErrorLevel 23
      Abort "Isolated installer test requires an exact marker."
    test_allowed:
  ${EndIf}
  IfFileExists "$INSTDIR\mypad.exe" 0 binary_available
    System::Call 'kernel32::CreateFileW(w "$INSTDIR\mypad.exe", i 0x40000000, i 0, p 0, i 3, i 0, p 0) p.r0'
    StrCmp $0 -1 binary_busy
    System::Call 'kernel32::CloseHandle(p r0)'
    Goto binary_available
    binary_busy:
      SetErrorLevel 24
      Abort "Close MyPad before installing the upgrade."
  binary_available:
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "${SOURCE}\mypad.exe"
  File "${SOURCE}\mypad_core.dll"
  File "${SOURCE}\mypad_search.exe"
  File "${SOURCE}\Scintilla.dll"
  File /oname=THIRD-PARTY-NOTICES.txt "${SOURCE}\THIRD-PARTY-NOTICES.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ${If} $TestInstall != "1"
    WriteRegStr HKCU "Software\mypad\MyPad" "" "$INSTDIR"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPad" "DisplayName" "MyPad"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPad" "DisplayVersion" "0.2.0"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPad" "Publisher" "MyPad"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPad" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPad" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPad" "DisplayIcon" "$INSTDIR\mypad.exe"
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPad" "NoModify" 1
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPad" "NoRepair" 1
    CreateDirectory "$SMPROGRAMS\MyPad"
    CreateShortcut "$SMPROGRAMS\MyPad\MyPad.lnk" "$INSTDIR\mypad.exe"
  ${EndIf}
SectionEnd
Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  IfFileExists "$INSTDIR\.mypad-test-install" preserve_registry
  ReadRegStr $R0 HKCU "Software\mypad\MyPad" ""
  ${If} $R0 == $INSTDIR
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MyPad"
    DeleteRegKey HKCU "Software\mypad\MyPad"
    Delete "$SMPROGRAMS\MyPad\MyPad.lnk"
    RMDir "$SMPROGRAMS\MyPad"
  ${EndIf}
  preserve_registry:
  Delete "$INSTDIR\mypad.exe"
  Delete "$INSTDIR\mypad_core.dll"
  Delete "$INSTDIR\mypad_search.exe"
  Delete "$INSTDIR\Scintilla.dll"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  ; Drafts, settings, backups and unknown files are always retained.
SectionEnd
