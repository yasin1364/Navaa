Unicode true
Target amd64-unicode
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
ManifestSupportedOS all
!include "MUI2.nsh"
!include "Sections.nsh"
!include "LogicLib.nsh"
!include "WinVer.nsh"
!ifndef BIN
!define BIN "target\x86_64-pc-windows-gnu\release\navaa.exe"
!endif
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\NavaaSpeed"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"
Name "Navaa"
OutFile "Navaa-1.8.0-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Navaa"
BrandingText "Navaa  •  1.8.0"
VIProductVersion "1.8.0.0"
VIAddVersionKey "ProductName" "Navaa"
VIAddVersionKey "FileVersion" "1.8.0"
VIAddVersionKey "FileDescription" "Navaa Setup"
VIAddVersionKey "LegalCopyright" "Navaa contributors"
!define MUI_ICON "navaa.ico"
!define MUI_UNICON "navaa.ico"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_NODESC
!define MUI_LANGDLL_ALLLANGUAGES
!define MUI_LANGDLL_ALWAYSSHOW
Var ConfirmedFolder
Var PriorFolder
Var Candidate
Var Kind
AllowRootDirInstall true
!insertmacro MUI_PAGE_COMPONENTS
!define MUI_DIRECTORYPAGE_VERIFYONLEAVE
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE ConfirmLocation
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Navaa.exe"
!define MUI_FINISHPAGE_TEXT "$(click)"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "Japanese"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "Arabic"
!insertmacro MUI_LANGUAGE "Farsi"

!include "installer-languages.nsh"

; The directory page owns $INSTDIR until it closes. Resolve into a separate
; variable: the directory control may write its text back after a leave callback.
; Only an explicitly confirmed destination is copied to $INSTDIR in the section.
Function CheckCandidate
  ; Result: empty / registered / missing / occupied / invalid.
  StrCpy $Kind "invalid"
  StrCpy $0 $Candidate
  System::Call 'kernel32::GetFileAttributesW(w r0) i .r1 ?e'
  Pop $2
  IntCmp $1 -1 absent
  IntOp $3 $1 & 16
  StrCmp $3 0 done
  StrCmp $Candidate $PriorFolder registered
  System::Call 'shlwapi::PathIsDirectoryEmptyW(w r0) i .r1'
  StrCmp $1 0 occupied
  StrCpy $Kind "empty"
  Return
  registered:
  StrCpy $Kind "registered"
  Return
  absent:
  ; ERROR_FILE_NOT_FOUND and ERROR_PATH_NOT_FOUND are valid for a new folder.
  StrCmp $2 2 missing
  StrCmp $2 3 missing done
  missing:
  StrCpy $Kind "missing"
  Return
  occupied:
  StrCpy $Kind "occupied"
  done:
FunctionEnd

Function ConfirmLocation
  StrCpy $ConfirmedFolder ""
  StrCpy $Candidate $INSTDIR
  StrCmp $Candidate "" invalid
  ; Unlike an existence-based path lookup, this works for new nested paths.
  StrCpy $0 $Candidate
  System::Call 'kernel32::GetFullPathNameW(w r0, i ${NSIS_MAX_STRLEN}, w .r1, p 0) i .r2'
  StrCmp $2 0 invalid
  IntCmp $2 ${NSIS_MAX_STRLEN} invalid normalized invalid
  normalized:
  StrCpy $Candidate $1
  StrCmp $Candidate "" invalid
  System::Call 'shlwapi::PathIsRootW(w r1) i .r2'
  StrCmp $2 0 strip child
  strip:
  StrCpy $3 $Candidate 1 -1
  StrCmp $3 "\" 0 inspect
  StrCpy $Candidate $Candidate -1
  Goto strip
  inspect:
  Call CheckCandidate
  StrCmp $Kind "invalid" invalid
  StrCmp $Kind "occupied" child confirm
  child:
  StrCpy $3 $Candidate 1 -1
  StrCmp $3 "\" 0 addSeparator
  StrCpy $Candidate $Candidate -1
  addSeparator:
  StrCpy $Candidate "$Candidate\Navaa"
  Call CheckCandidate
  StrCmp $Kind "invalid" invalid
  StrCmp $Kind "occupied" collision
  confirm:
  MessageBox MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION "$(choose)$\r$\n$\r$\n$Candidate" IDYES accepted
  Abort
  accepted:
  StrCmp $Kind "missing" 0 probe
  ClearErrors
  CreateDirectory "$Candidate"
  IfErrors invalid
  probe:
  ClearErrors
  GetTempFileName $4 "$Candidate"
  IfErrors invalid
  StrCmp $4 "" invalid
  ClearErrors
  Delete "$4"
  IfErrors invalid
  ; A different process may have populated the directory during confirmation.
  Call CheckCandidate
  StrCmp $Kind "empty" valid
  StrCmp $Kind "registered" valid
  StrCmp $Kind "occupied" collision invalid
  valid:
  StrCpy $ConfirmedFolder $Candidate
  ClearErrors
  Return
  collision:
  MessageBox MB_ICONEXCLAMATION|MB_OK "$(badfolder)$\r$\n$Candidate"
  Abort
  invalid:
  MessageBox MB_ICONEXCLAMATION|MB_OK "$(patherror)$\r$\n$Candidate"
  Abort
FunctionEnd

!macro stopNavaa
  FindWindow $0 "Navaa.Speed.Overlay.1"
  ${If} $0 != 0
    SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=2000
    StrCpy $1 30
    waitNavaa:
    Sleep 100
    FindWindow $0 "Navaa.Speed.Overlay.1"
    ${If} $0 != 0
      IntOp $1 $1 - 1
      IntCmp $1 0 failed failed waitNavaa
      failed:
      MessageBox MB_ICONEXCLAMATION|MB_OK "$(closeapp)" /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
!macroend



Section "Navaa" App
  SectionIn RO
  ${If} $ConfirmedFolder == ""
    MessageBox MB_ICONSTOP|MB_OK "$(patherror)" /SD IDOK
    Abort
  ${EndIf}
  StrCpy $INSTDIR $ConfirmedFolder
  SetShellVarContext current
  SetRegView 64
  ClearErrors
  SetOutPath "$INSTDIR"
  ${If} ${Errors}
    MessageBox MB_ICONSTOP|MB_OK "$(patherror)$\r$\n$INSTDIR" /SD IDOK
    Abort
  ${EndIf}
  !insertmacro stopNavaa
  File "/oname=Navaa.exe" "${BIN}"
  File "Guide-fa.txt"
  File "Phone-Link.cmd"
  File "Guide-en.txt"
  File "Notices.txt"
  File "LICENSE"
  WriteRegStr HKCU "Software\NavaaSpeed" "SetupLanguage" "$LANGUAGE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  ReadRegDWORD $2 HKCU "${UNKEY}" "DesktopLink"
  ${If} $2 == 1
    Delete "$DESKTOP\Navaa.lnk"
    DeleteRegValue HKCU "${UNKEY}" "DesktopLink"
  ${EndIf}
  CreateShortcut "$SMPROGRAMS\Navaa.lnk" "$INSTDIR\Navaa.exe"
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "Navaa"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "1.8.0"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\Navaa.exe"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  DeleteRegValue HKCU "${RUNKEY}" "NavaaSpeed"
SectionEnd

Section "$(startwin)" AutoStart
  ClearErrors
  WriteRegStr HKCU "${RUNKEY}" "NavaaSpeed" '"$INSTDIR\Navaa.exe" --startup'
  IfErrors 0 +2
  MessageBox MB_ICONEXCLAMATION|MB_OK "$(saveerr)" /SD IDOK
SectionEnd

Section /o "$(desktoplink)" DesktopLink
  SetShellVarContext current
  ClearErrors
  CreateShortcut "$DESKTOP\Navaa.lnk" "$INSTDIR\Navaa.exe"
  ${If} ${Errors}
    MessageBox MB_ICONEXCLAMATION|MB_OK "$(saveerr)" /SD IDOK
  ${Else}
    WriteRegDWORD HKCU "${UNKEY}" "DesktopLink" 1
  ${EndIf}
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  !insertmacro stopNavaa
  DeleteRegValue HKCU "${RUNKEY}" "NavaaSpeed"
  DeleteRegKey HKCU "Software\NavaaSpeed"
  ReadRegDWORD $0 HKCU "${UNKEY}" "DesktopLink"
  ${If} $0 == 1
    Delete "$DESKTOP\Navaa.lnk"
  ${EndIf}
  DeleteRegKey HKCU "${UNKEY}"
  Delete "$SMPROGRAMS\Navaa.lnk"
  Delete "$INSTDIR\Navaa.exe"
  Delete "$INSTDIR\Guide-fa.txt"
  Delete "$INSTDIR\Phone-Link.cmd"
  Delete "$INSTDIR\Guide-en.txt"
  Delete "$INSTDIR\Notices.txt"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
Function .onInit
  IfSilent 0 +2
  Abort
  StrCpy $LANGUAGE 1033
  !insertmacro MUI_LANGDLL_DISPLAY
  StrCpy $ConfirmedFolder ""
  SetRegView 64
  ReadRegStr $PriorFolder HKCU "${UNKEY}" "InstallLocation"
  ${If} $PriorFolder != ""
    StrCpy $INSTDIR $PriorFolder
  ${EndIf}
  ${IfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP|MB_OK "Navaa  •  Windows 10 / 11 x64" /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  ReadRegStr $0 HKCU "${UNKEY}" "DisplayVersion"
  ${If} $0 != ""
    ReadRegDWORD $2 HKCU "${UNKEY}" "DesktopLink"
    ${If} $2 == 1
      !insertmacro SelectSection ${DesktopLink}
    ${EndIf}
    ReadRegStr $1 HKCU "${RUNKEY}" "NavaaSpeed"
    ${If} $1 == ""
      !insertmacro UnselectSection ${AutoStart}
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.onInit
  SetRegView 64
  ReadRegStr $0 HKCU "Software\NavaaSpeed" "SetupLanguage"
  ${If} $0 != ""
    StrCpy $LANGUAGE $0
  ${EndIf}
FunctionEnd
