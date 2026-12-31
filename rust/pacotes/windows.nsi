; Instalador do Windows. Uso: makensis -INPUTCHARSET UTF8 -DVERSION=2.0.0 -DAPP=caminho\app.exe -DOUT=caminho\Setup.exe windows.nsi
; O botão de atualizar chama com /S --force-run; a versão antiga (1.x) também, com --updated.
Unicode true
!include MUI2.nsh
!include FileFunc.nsh

!define NAME "Análise de Partidas"
!define EXE "AnaliseDePartidas.exe"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AnaliseDePartidas"
; chave da versão 1.x: o electron-builder a calcula a partir de com.rafaelfelps.chessanalysis
!define OLD_KEY "Software\a085f4ec-f79d-5fe3-aaab-966be30c6941"

Name "${NAME}"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Analise de Partidas"
InstallDirRegKey HKCU "${KEY}" "InstallLocation"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "Instalador do ${NAME}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "GPL-3.0"

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

Section
  SetOutPath "$INSTDIR"
  ; o app que pediu a atualização leva um instante para fechar
  StrCpy $1 0
  retry:
    ClearErrors
    Delete "$INSTDIR\${EXE}"
    IfErrors 0 free
    Sleep 500
    IntOp $1 $1 + 1
    IntCmp $1 40 0 retry 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "Feche o ${NAME} e instale de novo." /SD IDOK
    SetErrorLevel 1
    Abort
  free:
  File "/oname=${EXE}" "${APP}"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"

  ; Tira a versão 1.x só depois de a nova estar no lugar. As análises dela continuam em %APPDATA%.
  ReadRegStr $0 HKCU "${OLD_KEY}" "InstallLocation"
  StrCmp $0 "" done
  FindFirst $2 $3 "$0\Uninstall *.exe"
  FindClose $2
  StrCmp $3 "" done
    InitPluginsDir
    CopyFiles /SILENT "$0\$3" "$PLUGINSDIR\antiga.exe"
    ExecWait '"$PLUGINSDIR\antiga.exe" /S /KEEP_APP_DATA /currentuser _?=$0'
  done:

  CreateShortCut "$DESKTOP\${NAME}.lnk" "$INSTDIR\${EXE}"
  CreateShortCut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "Publisher" "Rafael Felipe da Silva"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Desinstalar.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
SectionEnd

Function .onInstSuccess
  IfSilent 0 end
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "--force-run" $1
  IfErrors end
  Exec '"$INSTDIR\${EXE}"'
  end:
FunctionEnd

; As análises ficam em %APPDATA%\analise-de-partidas-rust, para o caso de instalar de novo
Section Uninstall
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$DESKTOP\${NAME}.lnk"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
