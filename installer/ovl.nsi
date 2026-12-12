Unicode true
!include "MUI2.nsh"

Name "ovl"
OutFile "${__FILEDIR__}..\dist\ovl-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\ovl"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Korean"
!insertmacro MUI_LANGUAGE "English"

Section "Install"
  nsExec::Exec 'taskkill /F /IM ovl.exe'
  Sleep 300
  SetOutPath "$INSTDIR"
  File "${__FILEDIR__}..\target\release\ovl.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortCut "$SMPROGRAMS\ovl.lnk" "$INSTDIR\ovl.exe"
  CreateShortCut "$SMSTARTUP\ovl.lnk" "$INSTDIR\ovl.exe"

  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ovl" "DisplayName" "ovl"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ovl" "DisplayVersion" "0.1.0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ovl" "Publisher" "CrashedSystem"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ovl" "DisplayIcon" "$INSTDIR\ovl.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ovl" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ovl" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ovl" "NoRepair" 1
SectionEnd

Section "Uninstall"
  nsExec::Exec 'taskkill /F /IM ovl.exe'
  Sleep 300
  Delete "$INSTDIR\ovl.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\ovl.lnk"
  Delete "$SMSTARTUP\ovl.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ovl"
SectionEnd
