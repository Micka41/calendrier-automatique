; Installateur Windows (NSIS), lance par construire.sh :
;   makensis -DVERSION=2026.12.2 -DEXE=chemin.exe -DSORTIE=installation.exe installation.nsi
; Installe pour l'utilisateur seul, donc sans droits d'administrateur.
; Options : /S sans aucune question, /D=dossier (en dernier).

Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user
ManifestDPIAware true

!include MUI2.nsh
!include FileFunc.nsh
!include WinVer.nsh
!include x64.nsh

!define NOM "Calendrier Automatique"
!define FICHIER "calendrier-auto.exe"
!define CLE "Software\Microsoft\Windows\CurrentVersion\Uninstall\calendrier-auto"

Name "${NOM}"
BrandingText "${NOM} ${VERSION}"
OutFile "${SORTIE}"
InstallDir "$LOCALAPPDATA\Programs\${NOM}"
; Une mise a jour reprend le dossier deja choisi.
InstallDirRegKey HKCU "${CLE}" "InstallLocation"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NOM}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Installation de ${NOM}"
VIAddVersionKey "LegalCopyright" "© 2026 Mickaël Picaud, GNU GPL v3"

!define MUI_ICON "..\assets\icone\calendrier.ico"
!define MUI_UNICON "..\assets\icone\calendrier.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "..\assets\icone\installation.bmp"
!define MUI_COMPONENTSPAGE_NODESC
!define MUI_FINISHPAGE_RUN "$INSTDIR\${FICHIER}"
!define MUI_FINISHPAGE_RUN_TEXT "Lancer ${NOM}"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "French"

; Windows refuse de remplacer un programme en cours d'utilisation.
!macro FERMER_APPLICATION un
Function ${un}FermerApplication
  encore:
    ; Avec sa classe : un dossier ouvert dans l'Explorateur peut porter le meme titre.
    FindWindow $0 "wxWindowNR" "${NOM}"
    IntCmp $0 0 fin
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION \
      "${NOM} est ouvert.$\r$\nFermez-le, puis cliquez sur Réessayer." /SD IDCANCEL IDRETRY encore
    SetErrorLevel 2
    Quit
  fin:
FunctionEnd
!macroend
!insertmacro FERMER_APPLICATION ""
!insertmacro FERMER_APPLICATION "un."

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "${NOM} demande Windows 10 ou 11, en 64 bits." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  ; Sur un PC ARM, seul Windows 11 (version 22000) sait executer un programme x64.
  ${If} ${IsNativeARM64}
  ${AndIfNot} ${AtLeastBuild} 22000
    MessageBox MB_OK|MB_ICONSTOP "Sur un PC ARM, ${NOM} demande Windows 11." /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
FunctionEnd

Section "${NOM}"
  SectionIn RO
  Call FermerApplication
  SetOutPath "$INSTDIR"
  File "/oname=${FICHIER}" "${EXE}"
  File "/oname=LICENSE.txt" "..\LICENSE"
  WriteUninstaller "$INSTDIR\desinstaller.exe"
  CreateShortcut "$SMPROGRAMS\${NOM}.lnk" "$INSTDIR\${FICHIER}"

  WriteRegStr HKCU "${CLE}" "DisplayName" "${NOM}"
  WriteRegStr HKCU "${CLE}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${CLE}" "DisplayIcon" "$INSTDIR\${FICHIER}"
  WriteRegStr HKCU "${CLE}" "Publisher" "Mickaël Picaud"
  WriteRegStr HKCU "${CLE}" "URLInfoAbout" "https://github.com/Micka41/calendrier-automatique"
  WriteRegStr HKCU "${CLE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${CLE}" "UninstallString" '"$INSTDIR\desinstaller.exe"'
  WriteRegStr HKCU "${CLE}" "QuietUninstallString" '"$INSTDIR\desinstaller.exe" /S'
  WriteRegDWORD HKCU "${CLE}" "NoModify" 1
  WriteRegDWORD HKCU "${CLE}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${CLE}" "EstimatedSize" $0
SectionEnd

Section "Raccourci sur le Bureau"
  CreateShortcut "$DESKTOP\${NOM}.lnk" "$INSTDIR\${FICHIER}"
SectionEnd

; Les calendriers et les reglages (%APPDATA%\mpicaud) sont gardes.
Section "Uninstall"
  Call un.FermerApplication
  Delete "$INSTDIR\${FICHIER}"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\desinstaller.exe"
  ; Sans /r : un dossier qui contient d'autres fichiers n'est pas touche.
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NOM}.lnk"
  Delete "$DESKTOP\${NOM}.lnk"
  DeleteRegKey HKCU "${CLE}"
SectionEnd
