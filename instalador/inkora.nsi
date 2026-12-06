; Instalador de Inkora (NSIS 3, Modern UI 2).
;
; Compilar desde la raíz del repositorio, con el ejecutable ya construido:
;   makensis /DVERSION=0.1.0 instalador\inkora.nsi
; Opcional: /DEXE=ruta\a\inkora.exe  /DSALIDA=ruta\del\instalador.exe
;
; Qué hace:
;   - Copia inkora.exe a "Archivos de programa\Inkora" (pide permisos de administrador).
;   - Accesos directos en el menú Inicio y, si se elige, en el escritorio.
;   - Asocia .ink (y el antiguo .inkora) con Inkora y su icono de documento.
;   - Aparece en "Aplicaciones instaladas" con su desinstalador.
;   - Al desinstalar pregunta si borrar también los ajustes y pinceles propios.

Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma

!ifndef VERSION
  !define VERSION "0.1.0"
!endif
!ifndef EXE
  !define EXE "..\target\release\inkora.exe"
!endif
!ifndef SALIDA
  !define SALIDA "..\target\release\Inkora-${VERSION}-instalador.exe"
!endif

!define NOMBRE "Inkora"
!define EDITOR "Inkora"
!define PROGID "Inkora.Documento"
!define CLAVE_DESINSTALAR "Software\Microsoft\Windows\CurrentVersion\Uninstall\Inkora"
!define CLAVE_APP "Software\Inkora"

!include "MUI2.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

Name "${NOMBRE}"
OutFile "${SALIDA}"
InstallDir "$PROGRAMFILES64\${NOMBRE}"
InstallDirRegKey HKLM "${CLAVE_APP}" "Carpeta"
RequestExecutionLevel admin
BrandingText "${NOMBRE} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1034 "ProductName" "${NOMBRE}"
VIAddVersionKey /LANG=1034 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1034 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1034 "FileDescription" "Instalador de ${NOMBRE}"
VIAddVersionKey /LANG=1034 "CompanyName" "${EDITOR}"
VIAddVersionKey /LANG=1034 "LegalCopyright" "${EDITOR}"

; --- Aspecto ---------------------------------------------------------------

!define MUI_ICON "..\assets\inkora.ico"
!define MUI_UNICON "..\assets\inkora.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "asistente.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "asistente.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "cabecera.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "cabecera.bmp"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_SMALLDESC

!define MUI_WELCOMEPAGE_TITLE "Bienvenido a ${NOMBRE} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Este asistente instalará ${NOMBRE}, un estudio de ilustración digital ligero pensado para dibujar con tableta.$\r$\n$\r$\nSe recomienda cerrar ${NOMBRE} antes de continuar, si ya estaba abierto.$\r$\n$\r$\nPulsa Siguiente para continuar."

!define MUI_FINISHPAGE_RUN "$INSTDIR\inkora.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir ${NOMBRE} ahora"
!define MUI_FINISHPAGE_LINK "Carpeta de ajustes y pinceles propios"
!define MUI_FINISHPAGE_LINK_LOCATION "$APPDATA\Inkora"

; --- Páginas ---------------------------------------------------------------

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Spanish"

; --- Secciones -------------------------------------------------------------

Section "${NOMBRE} (obligatorio)" SecPrograma
  SectionIn RO
  SetShellVarContext all
  SetOutPath "$INSTDIR"
  File "/oname=inkora.exe" "${EXE}"
  File "/oname=inkora.ico" "..\assets\inkora.ico"
  File "/oname=inkora_documento.ico" "..\assets\inkora_documento.ico"
  File "/oname=LICENCIA-iconos-phosphor.txt" "..\assets\LICENCIA-iconos-phosphor.txt"

  ; Tipografías libres (OFL / Apache) para la herramienta de texto, cada una
  ; con su licencia. Una actualización sustituye la carpeta entera.
  RMDir /r "$INSTDIR\fuentes"
  SetOutPath "$INSTDIR\fuentes"
  File /r "..\assets\fuentes\*.*"
  SetOutPath "$INSTDIR"

  WriteUninstaller "$INSTDIR\desinstalar.exe"
  WriteRegStr HKLM "${CLAVE_APP}" "Carpeta" "$INSTDIR"
  WriteRegStr HKLM "${CLAVE_APP}" "Version" "${VERSION}"

  ; Menú Inicio (directamente en la lista, como hacen los programas modernos).
  CreateShortcut "$SMPROGRAMS\${NOMBRE}.lnk" "$INSTDIR\inkora.exe" "" "$INSTDIR\inkora.exe" 0 \
    SW_SHOWNORMAL "" "Estudio de ilustración digital"

  ; Entrada en "Aplicaciones instaladas".
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "DisplayName" "${NOMBRE}"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "Publisher" "${EDITOR}"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "DisplayIcon" "$INSTDIR\inkora.exe,0"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "QuietUninstallString" '"$INSTDIR\desinstalar.exe" /S'
  WriteRegDWORD HKLM "${CLAVE_DESINSTALAR}" "NoModify" 1
  WriteRegDWORD HKLM "${CLAVE_DESINSTALAR}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKLM "${CLAVE_DESINSTALAR}" "EstimatedSize" "$0"

  ; Inkora aparece en "Abrir con" para imágenes aunque no se asocie .ink.
  WriteRegStr HKLM "Software\Classes\Applications\inkora.exe" "FriendlyAppName" "${NOMBRE}"
  WriteRegStr HKLM "Software\Classes\Applications\inkora.exe\shell\open\command" "" '"$INSTDIR\inkora.exe" "%1"'
  WriteRegStr HKLM "Software\Classes\Applications\inkora.exe\SupportedTypes" ".ink" ""
  WriteRegStr HKLM "Software\Classes\Applications\inkora.exe\SupportedTypes" ".inkora" ""
  WriteRegStr HKLM "Software\Classes\Applications\inkora.exe\SupportedTypes" ".png" ""
  WriteRegStr HKLM "Software\Classes\Applications\inkora.exe\SupportedTypes" ".jpg" ""
  WriteRegStr HKLM "Software\Classes\Applications\inkora.exe\SupportedTypes" ".jpeg" ""
  WriteRegStr HKLM "Software\Classes\Applications\inkora.exe\SupportedTypes" ".webp" ""
  WriteRegStr HKLM "Software\Classes\Applications\inkora.exe\SupportedTypes" ".bmp" ""
SectionEnd

Section "Asociar los archivos .ink con ${NOMBRE}" SecAsociar
  ; Tipo de documento con su icono propio (recurso 2 de inkora.exe).
  WriteRegStr HKLM "Software\Classes\${PROGID}" "" "Ilustración de ${NOMBRE}"
  WriteRegStr HKLM "Software\Classes\${PROGID}" "FriendlyTypeName" "Ilustración de ${NOMBRE}"
  WriteRegStr HKLM "Software\Classes\${PROGID}\DefaultIcon" "" "$INSTDIR\inkora.exe,-2"
  WriteRegStr HKLM "Software\Classes\${PROGID}\shell" "" "open"
  WriteRegStr HKLM "Software\Classes\${PROGID}\shell\open" "" "Abrir con ${NOMBRE}"
  WriteRegStr HKLM "Software\Classes\${PROGID}\shell\open\command" "" '"$INSTDIR\inkora.exe" "%1"'

  ; Las dos extensiones (la antigua sigue abriéndose).
  WriteRegStr HKLM "Software\Classes\.ink" "" "${PROGID}"
  WriteRegStr HKLM "Software\Classes\.ink" "Content Type" "application/x-inkora"
  WriteRegStr HKLM "Software\Classes\.ink\OpenWithProgids" "${PROGID}" ""
  WriteRegStr HKLM "Software\Classes\.inkora" "" "${PROGID}"
  WriteRegStr HKLM "Software\Classes\.inkora\OpenWithProgids" "${PROGID}" ""

  ; "Programas predeterminados" de Windows.
  WriteRegStr HKLM "${CLAVE_APP}\Capabilities" "ApplicationName" "${NOMBRE}"
  WriteRegStr HKLM "${CLAVE_APP}\Capabilities" "ApplicationDescription" "Estudio de ilustración digital"
  WriteRegStr HKLM "${CLAVE_APP}\Capabilities\FileAssociations" ".ink" "${PROGID}"
  WriteRegStr HKLM "${CLAVE_APP}\Capabilities\FileAssociations" ".inkora" "${PROGID}"
  WriteRegStr HKLM "Software\RegisteredApplications" "${NOMBRE}" "${CLAVE_APP}\Capabilities"
  WriteRegDWORD HKLM "${CLAVE_APP}" "Asociado" 1

  ; Que el Explorador repinte los iconos ya mismo.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Acceso directo en el escritorio" SecEscritorio
  SetShellVarContext all
  CreateShortcut "$DESKTOP\${NOMBRE}.lnk" "$INSTDIR\inkora.exe" "" "$INSTDIR\inkora.exe" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecPrograma} "El programa. Ocupa muy poco y no instala nada más."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAsociar} "Doble clic en un archivo .ink lo abre en ${NOMBRE}, y los archivos muestran su icono."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecEscritorio} "Un icono de ${NOMBRE} en el escritorio."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "${NOMBRE} necesita Windows de 64 bits."
    Abort
  ${EndIf}
  SetRegView 64
  ; Una actualización reutiliza la carpeta de la instalación anterior.
  ReadRegStr $0 HKLM "${CLAVE_APP}" "Carpeta"
  ${If} $0 != ""
    StrCpy $INSTDIR $0
  ${EndIf}
FunctionEnd

; --- Desinstalador ---------------------------------------------------------

Function un.onInit
  SetRegView 64
FunctionEnd

Section "Uninstall"
  SetShellVarContext all
  Delete "$INSTDIR\inkora.exe"
  Delete "$INSTDIR\inkora.ico"
  Delete "$INSTDIR\inkora_documento.ico"
  Delete "$INSTDIR\LICENCIA-iconos-phosphor.txt"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir /r "$INSTDIR\fuentes"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\${NOMBRE}.lnk"
  Delete "$DESKTOP\${NOMBRE}.lnk"

  ; Solo se quita la asociación si sigue siendo nuestra.
  ReadRegStr $0 HKLM "Software\Classes\.ink" ""
  ${If} $0 == "${PROGID}"
    DeleteRegValue HKLM "Software\Classes\.ink" ""
  ${EndIf}
  ReadRegStr $0 HKLM "Software\Classes\.inkora" ""
  ${If} $0 == "${PROGID}"
    DeleteRegValue HKLM "Software\Classes\.inkora" ""
  ${EndIf}
  DeleteRegValue HKLM "Software\Classes\.ink\OpenWithProgids" "${PROGID}"
  DeleteRegValue HKLM "Software\Classes\.inkora\OpenWithProgids" "${PROGID}"
  DeleteRegValue HKLM "Software\Classes\.ink" "Content Type"
  DeleteRegKey /ifempty HKLM "Software\Classes\.ink\OpenWithProgids"
  DeleteRegKey /ifempty HKLM "Software\Classes\.ink"
  DeleteRegKey /ifempty HKLM "Software\Classes\.inkora\OpenWithProgids"
  DeleteRegKey /ifempty HKLM "Software\Classes\.inkora"
  DeleteRegKey HKLM "Software\Classes\${PROGID}"
  DeleteRegKey HKLM "Software\Classes\Applications\inkora.exe"
  DeleteRegValue HKLM "Software\RegisteredApplications" "${NOMBRE}"
  DeleteRegKey HKLM "${CLAVE_APP}"
  DeleteRegKey HKLM "${CLAVE_DESINSTALAR}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  ; Los ajustes, pinceles propios y tamaños de documento son del usuario:
  ; se conservan salvo que pida borrarlos (en modo silencioso, se conservan).
  SetShellVarContext current
  IfFileExists "$APPDATA\Inkora\*.*" 0 fin
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 \
      "¿Borrar también tus ajustes, atajos y pinceles propios?$\r$\n($APPDATA\Inkora)$\r$\n$\r$\nSi vas a volver a instalar ${NOMBRE}, elige No." \
      /SD IDNO IDNO fin
    RMDir /r "$APPDATA\Inkora"
    RMDir /r "$LOCALAPPDATA\Inkora"
  fin:
SectionEnd
