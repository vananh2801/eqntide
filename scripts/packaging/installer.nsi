!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!ifndef PACKAGE_DIR
    !error "Pass /DPACKAGE_DIR=<absolute dist/windows/version directory> after packaging Windows."
!endif
!include "${PACKAGE_DIR}\installer-config.nsh"

Name "EqnTide"
OutFile "${PACKAGE_DIR}\eqntide-${APP_VERSION}-windows-${APP_ARCH}-setup.exe"
InstallDir "$PROGRAMFILES64\EqnTide"
InstallDirRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide" "InstallLocation"
RequestExecutionLevel admin

; Interface Settings
!define MUI_ABORTWARNING
!define MUI_ICON "${PACKAGE_DIR}\windows-stage\icons\icon.ico"
!define MUI_UNICON "${PACKAGE_DIR}\windows-stage\icons\icon.ico"

; Pages
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Launch EqnTide now"
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchDesktopAsUser
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Var PowershellExe

Function .onInit
    SetRegView 64
    SetShellVarContext all
    StrCpy $PowershellExe "powershell.exe"
    IfFileExists "$WINDIR\sysnative\WindowsPowerShell\v1.0\powershell.exe" 0 +2
        StrCpy $PowershellExe "$WINDIR\sysnative\WindowsPowerShell\v1.0\powershell.exe"
    ${If} $INSTDIR == "$PROGRAMFILES64\EqnTide"
        ReadRegStr $0 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide" "InstallLocation"
        ${If} $0 != ""
            StrCpy $INSTDIR $0
        ${EndIf}
    ${EndIf}
FunctionEnd

Function un.onInit
    SetRegView 64
    SetShellVarContext all
    StrCpy $PowershellExe "powershell.exe"
    IfFileExists "$WINDIR\sysnative\WindowsPowerShell\v1.0\powershell.exe" 0 +2
        StrCpy $PowershellExe "$WINDIR\sysnative\WindowsPowerShell\v1.0\powershell.exe"
FunctionEnd

Function LaunchDesktopAsUser
    ; Dispatch through Explorer so the desktop app runs at normal user integrity
    ; instead of inheriting the elevated installer token.
    Exec '"$WINDIR\explorer.exe" "$INSTDIR\eqntide-desktop.exe"'
FunctionEnd

Section "MainSection" SEC01
    SetRegView 64
    SetShellVarContext all

    ; Stop only this installation's bridge and desktop before replacing executables.
    InitPluginsDir
    SetOutPath "$PLUGINSDIR"
    File "${PACKAGE_DIR}\windows-stage\scripts\install-bridge-startup.ps1"
    File "${PACKAGE_DIR}\windows-stage\scripts\common.ps1"
    nsExec::ExecToLog '"$PowershellExe" -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "$PLUGINSDIR\install-bridge-startup.ps1" -BaseDir "$INSTDIR" -Stop -IncludeDesktop'
    Pop $0
    ${If} $0 != 0
        MessageBox MB_ICONEXCLAMATION "Could not stop running EqnTide processes. Close EqnTide and run Setup again." /SD IDOK
        Abort
    ${EndIf}

    ; Retire legacy per-user installations (<= v1.10.0) while preserving %APPDATA%\eqntide\EqnTide\config\.
    IfFileExists "$LOCALAPPDATA\Programs\EqnTide\*.*" 0 legacy_peruser_stop_done
        nsExec::ExecToLog '"$PowershellExe" -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "$PLUGINSDIR\install-bridge-startup.ps1" -BaseDir "$LOCALAPPDATA\Programs\EqnTide" -Stop -IncludeDesktop'
        Pop $0
        ${If} $0 != 0
            MessageBox MB_ICONEXCLAMATION "Could not stop running legacy EqnTide processes. Close EqnTide and run Setup again." /SD IDOK
            Abort
        ${EndIf}
legacy_peruser_stop_done:
    DeleteRegKey HKCU "Software\Classes\eqntide"
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide"
    SetShellVarContext current
    Delete "$APPDATA\Microsoft\Windows\Start Menu\Programs\Startup\EqnTide Bridge.vbs"
    Delete "$SMPROGRAMS\EqnTide\*.lnk"
    RMDir /r "$SMPROGRAMS\EqnTide"
    Delete "$DESKTOP\EqnTide.lnk"
    SetShellVarContext all
    ${If} $INSTDIR != "$LOCALAPPDATA\Programs\EqnTide"
        RMDir /r "$LOCALAPPDATA\Programs\EqnTide"
    ${EndIf}

    SetOutPath "$INSTDIR"
    ; Retire the legacy shell only after the user has closed it.
legacy_retry:
    IfFileExists "$INSTDIR\EqnTide.exe" 0 legacy_done
    ClearErrors
    Delete "$INSTDIR\EqnTide.exe"
    IfErrors 0 legacy_done
    MessageBox MB_RETRYCANCEL "Close the old EqnTide application before installing the Rust desktop." /SD IDCANCEL IDRETRY legacy_retry
    Abort
legacy_done:
    File "${PACKAGE_DIR}\windows-stage\eqntide-desktop.exe"
    File "${PACKAGE_DIR}\windows-stage\eqntide-cli.exe"
    File "${PACKAGE_DIR}\windows-stage\start-server.bat"
    File "${PACKAGE_DIR}\windows-stage\install-addins.bat"
    File "${PACKAGE_DIR}\windows-stage\register-uri.ps1"
    File "${PACKAGE_DIR}\windows-stage\common.ps1"
    File "${PACKAGE_DIR}\windows-stage\README.md"
    File "${PACKAGE_DIR}\windows-stage\LICENSE"
    File "${PACKAGE_DIR}\windows-stage\THIRD-PARTY.txt"
    ; Remove the separate legacy notice installed by the first v1.18.0 build.
    Delete "$INSTDIR\LICENSE-MIT"
    File "${PACKAGE_DIR}\windows-stage\NOTICE"

    SetOutPath "$INSTDIR\scripts"
    File /r "${PACKAGE_DIR}\windows-stage\scripts\*.*"

    SetOutPath "$INSTDIR\fonts"
    File /r "${PACKAGE_DIR}\windows-stage\fonts\*.*"
    SetOutPath "$INSTDIR\icons"
    File /r "${PACKAGE_DIR}\windows-stage\icons\*.*"

    ; Clean assets shipped by older Office.js-based releases.
    RMDir /r "$INSTDIR\word-addin"

    SetOutPath "$INSTDIR\wps-addin"
    File /r "${PACKAGE_DIR}\windows-stage\wps-addin\*.*"

    SetOutPath "$INSTDIR\wps-slides-addin"
    File /r "${PACKAGE_DIR}\windows-stage\wps-slides-addin\*.*"

    SetOutPath "$INSTDIR\word-template"
    File "${PACKAGE_DIR}\windows-stage\word-template\EqnTide.dotm"

    SetOutPath "$INSTDIR\powerpoint-template"
    File "${PACKAGE_DIR}\windows-stage\powerpoint-template\EqnTide.ppam"

    ; Machine-wide URI protocol registration (64-bit HKLM)
    WriteRegStr HKLM "Software\Classes\eqntide" "" "URL:EqnTide Protocol"
    WriteRegStr HKLM "Software\Classes\eqntide" "URL Protocol" ""
    WriteRegStr HKLM "Software\Classes\eqntide\shell\open\command" "" '$\"$INSTDIR\eqntide-desktop.exe$\" $\"%1$\"'

    ; All Users shortcuts (recreate cleanly and flush Start Menu + Explorer icon cache)
    Delete "$SMPROGRAMS\EqnTide\*.lnk"
    RMDir /r "$SMPROGRAMS\EqnTide"
    Delete "$DESKTOP\EqnTide.lnk"
    System::Call 'shell32::SHChangeNotify(i 0x0001000, i 0x0005, w "$SMPROGRAMS", p 0)'

    CreateDirectory "$SMPROGRAMS\EqnTide"
    CreateShortcut "$SMPROGRAMS\EqnTide\EqnTide.lnk" "$INSTDIR\eqntide-desktop.exe" "" "$INSTDIR\icons\icon.ico" 0
    CreateShortcut "$SMPROGRAMS\EqnTide\Start Bridge Server.lnk" "$INSTDIR\start-server.bat" "" "$INSTDIR\icons\icon.ico" 0
    CreateShortcut "$SMPROGRAMS\EqnTide\Uninstall.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\icons\icon.ico" 0
    CreateShortcut "$DESKTOP\EqnTide.lnk" "$INSTDIR\eqntide-desktop.exe" "" "$INSTDIR\eqntide-desktop.exe" 0
    System::Call 'shell32::SHChangeNotify(i 0x0001000, i 0x0005, w "$SMPROGRAMS\EqnTide", p 0)'
    System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0, p 0, p 0)'
    IfFileExists "$SYSDIR\ie4uinit.exe" 0 +2
        ExecWait '"$SYSDIR\ie4uinit.exe" -show'

    ; Machine-wide Uninstaller and per-user login session setup hook
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide" "DisplayName" "EqnTide - Equation Editor & Converter"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide" "InstallLocation" "$INSTDIR"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide" "DisplayIcon" "$INSTDIR\eqntide-desktop.exe,0"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide" "Publisher" "EqnTide"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide" "DisplayVersion" "${APP_VERSION}"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "EqnTideSession" 'wscript.exe "$INSTDIR\scripts\launch-session-setup.vbs"'

    ; Configure per-user bridge supervisor and Office/WPS add-ins immediately for the active profile.
    nsExec::ExecToLog '"$PowershellExe" -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "$INSTDIR\scripts\install-bridge-startup.ps1" -BaseDir "$INSTDIR" -NoStartup'
    Pop $0
    ${If} $0 != 0
        MessageBox MB_ICONEXCLAMATION "Background bridge setup failed. Run scripts\install-bridge-startup.ps1 to retry." /SD IDOK
    ${EndIf}

    nsExec::ExecToLog '"$PowershellExe" -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "$INSTDIR\scripts\install-session-addins.ps1" -BaseDir "$INSTDIR" -Force -NoBridge -Strict'
    Pop $0
    ${If} $0 != 0
        MessageBox MB_ICONEXCLAMATION "EqnTide desktop was installed. Add-in setup failed; close Microsoft Word, PowerPoint, and WPS Office and rerun scripts\install-addin.ps1." /SD IDOK
    ${EndIf}

    ${GetParameters} $0
    ClearErrors
    ${GetOptions} $0 "/RESTART" $1
    ${IfNot} ${Errors}
        IfSilent 0 +2
            Call LaunchDesktopAsUser
    ${EndIf}
SectionEnd

Section "Uninstall"
    SetRegView 64
    SetShellVarContext all

    IfFileExists "$INSTDIR\scripts\install-bridge-startup.ps1" 0 bridge_uninstall_done
        nsExec::ExecToLog '"$PowershellExe" -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "$INSTDIR\scripts\install-bridge-startup.ps1" -BaseDir "$INSTDIR" -Uninstall'
        Pop $0
        ${If} $0 != 0
            MessageBox MB_ICONEXCLAMATION "Could not stop EqnTide processes. Close EqnTide and retry uninstall." /SD IDOK
            Abort
        ${EndIf}
bridge_uninstall_done:

    IfFileExists "$INSTDIR\scripts\install-addin.ps1" 0 addin_uninstall_done
addin_uninstall_retry:
        nsExec::ExecToLog '"$PowershellExe" -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "$INSTDIR\scripts\install-addin.ps1" -Uninstall'
        Pop $0
        ${If} $0 != 0
            MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Could not remove Office or WPS add-in files. Close Microsoft Word, PowerPoint, and WPS Office and retry uninstall." /SD IDCANCEL IDRETRY addin_uninstall_retry
            Abort
        ${EndIf}
addin_uninstall_done:

    ; Switch to current user context so $APPDATA resolves to %APPDATA% (not ProgramData).
    SetShellVarContext current
    Delete "$APPDATA\Microsoft\Windows\Start Menu\Programs\Startup\EqnTide Bridge.vbs"

    ; Fallback cleanup for Word Template Add-in and registry
    Delete "$APPDATA\Microsoft\Word\STARTUP\EqnTide.dotm"
    DeleteRegValue HKCU "Software\Microsoft\Office\16.0\WEF\Developer" "EqnTide"

    ; Fallback cleanup for PowerPoint Add-in and registry
    Delete "$APPDATA\Microsoft\AddIns\EqnTide.ppam"
    DeleteRegKey HKCU "Software\Microsoft\Office\14.0\PowerPoint\AddIns\EqnTide"
    DeleteRegKey HKCU "Software\Microsoft\Office\15.0\PowerPoint\AddIns\EqnTide"
    DeleteRegKey HKCU "Software\Microsoft\Office\16.0\PowerPoint\AddIns\EqnTide"

    ; Fallback cleanup for WPS Office Add-ins (Writer and Presentation)
    RMDir /r "$APPDATA\Kingsoft\wps\jsaddons\EqnTide"
    RMDir /r "$APPDATA\Kingsoft\wps\jsaddons\EqnTide_1.0.0"
    RMDir /r "$APPDATA\Kingsoft\wps\jsaddons\EqnTideSlides"
    RMDir /r "$APPDATA\Kingsoft\wps\jsaddons\EqnTideSlides_1.0.0"
    RMDir "$APPDATA\Kingsoft\wps\jsaddons"
    RMDir "$APPDATA\Kingsoft\wps"
    RMDir "$APPDATA\Kingsoft"
    SetShellVarContext all

    ; Remove runtime logs and lock/endpoint data
    RMDir /r "$LOCALAPPDATA\EqnTide"
    RMDir /r "$LOCALAPPDATA\eqntide\EqnTide"
    RMDir "$LOCALAPPDATA\eqntide"

    ; Remove All Users shortcuts and refresh shell
    Delete "$DESKTOP\EqnTide.lnk"
    RMDir /r "$SMPROGRAMS\EqnTide"
    System::Call 'shell32::SHChangeNotify(i 0x0001000, i 0x0005, w "$SMPROGRAMS", p 0)'
    System::Call 'shell32::SHChangeNotify(i 0x8000000, i 0, p 0, p 0)'

    RMDir /r "$INSTDIR\fonts"
    RMDir /r "$INSTDIR\icons"

    RMDir /r "$INSTDIR\scripts"

    ; Remove files
    RMDir /r "$INSTDIR\word-addin"
    RMDir /r "$INSTDIR\wps-addin"
    RMDir /r "$INSTDIR\wps-slides-addin"
    RMDir /r "$INSTDIR\word-template"
    RMDir /r "$INSTDIR\powerpoint-template"
    Delete "$INSTDIR\eqntide-desktop.exe"
    Delete "$INSTDIR\eqntide-cli.exe"
    Delete "$INSTDIR\start-server.bat"
    Delete "$INSTDIR\install-addins.bat"
    Delete "$INSTDIR\register-uri.ps1"
    Delete "$INSTDIR\common.ps1"
    Delete "$INSTDIR\README.md"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\THIRD-PARTY.txt"
    Delete "$INSTDIR\LICENSE-MIT"
    Delete "$INSTDIR\NOTICE"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"

    DeleteRegValue HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "EqnTideSession"
    DeleteRegKey HKLM "Software\Classes\eqntide"

    ; Remove uninstaller registry
    DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\EqnTide"
SectionEnd
