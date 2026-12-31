!include "MUI2.nsh"

Name "OxideClean"
OutFile "dist/OxideClean-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\OxideClean"
InstallDirRegKey HKCU "Software\OxideClean" "InstallDir"
RequestExecutionLevel user
SetCompressor zlib

!define MUI_ABORTWARNING
!define MUI_ICON "src-tauri/icons/icon.ico"
!define MUI_UNICON "src-tauri/icons/icon.ico"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\oxide-clean.exe"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

VIProductVersion "1.6.0.0"
VIFileVersion "1.6.0.0"
VIAddVersionKey /LANG=${LANG_ENGLISH} "ProductName" "OxideClean Setup"
VIAddVersionKey /LANG=${LANG_ENGLISH} "CompanyName" "SYN606"
VIAddVersionKey /LANG=${LANG_ENGLISH} "LegalCopyright" "Copyright (c) 2026 SYN606 (Apache-2.0)"
VIAddVersionKey /LANG=${LANG_ENGLISH} "FileDescription" "OxideClean Windows Installer"
VIAddVersionKey /LANG=${LANG_ENGLISH} "FileVersion" "1.6.0.0"
VIAddVersionKey /LANG=${LANG_ENGLISH} "ProductVersion" "1.6.0"

Section "OxideClean Core (Required)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "dist/oxide-clean.exe"
  File "dist/WebView2Loader.dll"

  WriteRegStr HKCU "Software\OxideClean" "InstallDir" "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Add/Remove Programs entry
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "DisplayName" "OxideClean"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "DisplayIcon" "$INSTDIR\oxide-clean.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "DisplayVersion" "1.6.0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "Publisher" "SYN606"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean" "NoRepair" 1
SectionEnd

Section "Start Menu Shortcuts" SecStartMenu
  CreateDirectory "$SMPROGRAMS\OxideClean"
  CreateShortcut "$SMPROGRAMS\OxideClean\OxideClean.lnk" "$INSTDIR\oxide-clean.exe"
  CreateShortcut "$SMPROGRAMS\OxideClean\Uninstall OxideClean.lnk" "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Desktop Shortcut" SecDesktop
  CreateShortcut "$DESKTOP\OxideClean.lnk" "$INSTDIR\oxide-clean.exe"
SectionEnd

Section /o "Launch on Windows Startup" SecStartup
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "OxideClean" '"$INSTDIR\oxide-clean.exe"'
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "Core OxideClean application and WebView2 runtime loader."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecStartMenu} "Add OxideClean and Uninstaller shortcuts to the Windows Start Menu."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Create an OxideClean shortcut on your Desktop."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecStartup} "Automatically launch OxideClean when you sign in to Windows."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  Delete "$INSTDIR\oxide-clean.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\OxideClean\OxideClean.lnk"
  Delete "$SMPROGRAMS\OxideClean\Uninstall OxideClean.lnk"
  RMDir "$SMPROGRAMS\OxideClean"
  Delete "$DESKTOP\OxideClean.lnk"

  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "OxideClean"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OxideClean"
  DeleteRegKey HKCU "Software\OxideClean"
SectionEnd
