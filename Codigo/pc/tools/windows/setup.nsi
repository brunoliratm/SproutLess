Unicode true
RequestExecutionLevel user
ManifestDPIAware true
!include "MUI2.nsh"
!include "x64.nsh"

Name "Sproutless"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Sproutless"
SetCompressor /FINAL zlib
!define REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Sproutless"
!define MUI_ICON "${DATA}/game.ico"
!define MUI_UNICON "${DATA}/game.ico"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Sproutless"
VIAddVersionKey "FileDescription" "Sproutless Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Sproutless"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Sproutless.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "PortugueseBR"
!insertmacro MUI_LANGUAGE "Spanish"

LangString Requires64 ${LANG_ENGLISH} "Sproutless requires 64-bit Windows."
LangString Requires64 ${LANG_PORTUGUESEBR} "Sproutless requer o Windows de 64 bits."
LangString Requires64 ${LANG_SPANISH} "Sproutless requiere Windows de 64 bits."

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "$(Requires64)" /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section
  SetRegView 64
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "${DATA}/Sproutless.exe"
  File "${DATA}/SDL2.dll"
  File "${DATA}/Notices.txt"
  File "${DATA}/SDL2-LICENSE.txt"
  File "${DATA}/MinGW-LICENSE.txt"
  File "${DATA}/rust-COPYRIGHT-library.html"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Sproutless.lnk" "$INSTDIR\Sproutless.exe"
  CreateShortcut "$DESKTOP\Sproutless.lnk" "$INSTDIR\Sproutless.exe"
  WriteRegStr HKCU "${REGKEY}" "DisplayName" "Sproutless"
  WriteRegStr HKCU "${REGKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${REGKEY}" "DisplayIcon" "$INSTDIR\Sproutless.exe"
  WriteRegStr HKCU "${REGKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REGKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${REGKEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${REGKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${REGKEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetRegView 64
  SetShellVarContext current
  Delete "$SMPROGRAMS\Sproutless.lnk"
  Delete "$DESKTOP\Sproutless.lnk"
  Delete "$INSTDIR\Sproutless.exe"
  Delete "$INSTDIR\SDL2.dll"
  Delete "$INSTDIR\Notices.txt"
  Delete "$INSTDIR\SDL2-LICENSE.txt"
  Delete "$INSTDIR\MinGW-LICENSE.txt"
  Delete "$INSTDIR\rust-COPYRIGHT-library.html"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${REGKEY}"
SectionEnd
