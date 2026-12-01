Unicode True
!include "MUI2.nsh"
!define VERSION "0.3.1"

Name "nullcleaner"
OutFile "..\target\release-dist\nullcleaner-${VERSION}-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\nullcleaner"
InstallDirRegKey HKCU "Software\nullcleaner" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Install"
    SetOutPath "$INSTDIR"
    File "..\target\release\nullcleaner.exe"
    WriteUninstaller "$INSTDIR\uninstall.exe"
    CreateDirectory "$SMPROGRAMS\nullcleaner"
    CreateShortcut "$SMPROGRAMS\nullcleaner\nullcleaner.lnk" "$INSTDIR\nullcleaner.exe"
    CreateShortcut "$SMPROGRAMS\nullcleaner\Uninstall.lnk" "$INSTDIR\uninstall.exe"
    WriteRegStr HKCU "Software\nullcleaner" "InstallDir" "$INSTDIR"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\nullcleaner" "DisplayName" "nullcleaner"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\nullcleaner" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\nullcleaner" "DisplayIcon" "$INSTDIR\nullcleaner.exe"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\nullcleaner" "UninstallString" '"$INSTDIR\uninstall.exe"'
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\nullcleaner" "NoModify" 1
    WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\nullcleaner" "NoRepair" 1
SectionEnd

Section "Uninstall"
    Delete "$INSTDIR\nullcleaner.exe"
    Delete "$INSTDIR\uninstall.exe"
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\nullcleaner\nullcleaner.lnk"
    Delete "$SMPROGRAMS\nullcleaner\Uninstall.lnk"
    RMDir "$SMPROGRAMS\nullcleaner"
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\nullcleaner"
    DeleteRegKey HKCU "Software\nullcleaner"
SectionEnd
