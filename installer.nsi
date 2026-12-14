!include "MUI2.nsh"

Name "OxideClean"
OutFile "dist/OxideClean-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\OxideClean"
InstallDirRegKey HKCU "Software\OxideClean" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ABORTWARNING
!define MUI_ICON "src-tauri/icons/icon.ico"
!define MUI_UNICON "src-tauri/icons/icon.ico"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\oxide-clean.exe"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "OxideClean" SecMain
  SetOutPath "$INSTDIR"
  File "dist/oxide-clean.exe"
  File "dist/WebView2Loader.dll"

  WriteRegStr HKCU "Software\OxideClean" "InstallDir" "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Add/Remove Programs entry
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "DisplayName" "OxideClean"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "DisplayIcon" "$INSTDIR\oxide-clean.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "DisplayVersion" "1.0.0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "Publisher" "OxideClean"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "NoRepair" 1

  ; Shortcuts
  CreateDirectory "$SMPROGRAMS\OxideClean"
  CreateShortcut "$SMPROGRAMS\OxideClean\OxideClean.lnk" "$INSTDIR\oxide-clean.exe"
  CreateShortcut "$SMPROGRAMS\OxideClean\Uninstall OxideClean.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\OxideClean.lnk" "$INSTDIR\oxide-clean.exe"
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\oxide-clean.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\OxideClean\OxideClean.lnk"
  Delete "$SMPROGRAMS\OxideClean\Uninstall OxideClean.lnk"
  RMDir "$SMPROGRAMS\OxideClean"
  Delete "$DESKTOP\OxideClean.lnk"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean"
  DeleteRegKey HKCU "Software\OxideClean"
SectionEnd
