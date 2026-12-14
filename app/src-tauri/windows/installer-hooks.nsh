; The Windows installer's hooks (ATM-1011; tauri.release.conf.json, bundle.windows.nsis.installerHooks).
;
; The atm CLI on the user's PATH, as the macOS cask links it: Tauri installs atm.exe beside the app, in $INSTDIR, and the
; installer adds that folder to the user's Path, the uninstaller takes it out. PowerShell edits the registry value rather
; than NSIS, whose strings are 1024 characters at most: a longer Path read with ReadRegStr comes back empty, and writing
; it back would lose it. The value keeps its type (REG_EXPAND_SZ, so the %VARIABLES% in it stay), and the folder reaches
; PowerShell through the environment, never inside its command. Windows then tells running programs (Explorer, so a new
; terminal) that the environment changed. An update runs the installer again: the folder is listed once, whatever runs.

!include WinMessages.nsh

!macro ATM_USER_PATH ACTION
  System::Call 'Kernel32::SetEnvironmentVariable(t "ATM_INSTALL_DIR", t "$INSTDIR") i'
  System::Call 'Kernel32::SetEnvironmentVariable(t "ATM_PATH_ACTION", t "${ACTION}") i'
  nsExec::ExecToLog `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$dir = $$env:ATM_INSTALL_DIR.TrimEnd('\'); $$key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment'); $$old = [string]$$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames'); $$kind = if ($$key.GetValueNames() -contains 'Path') { $$key.GetValueKind('Path') } else { [Microsoft.Win32.RegistryValueKind]::ExpandString }; $$parts = @($$old -split ';' | Where-Object { $$_ -and $$_.TrimEnd('\') -ne $$dir }); if ($$env:ATM_PATH_ACTION -eq 'add') { $$parts += $$dir }; $$new = $$parts -join ';'; if ($$new -ne $$old) { $$key.SetValue('Path', $$new, $$kind) }"`
  Pop $0
  SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
!macroend

; The dashboard server (`atm service`) runs atm.exe from $INSTDIR, and Windows doesn't replace or delete a running
; program's file: the installer asks only the app to close, so an update would fail to write atm.exe and an uninstall
; would leave it (and the folder) behind. The installed atm stops it first, as `atm service stop` does, waiting until it
; has gone; the next `atm service` starts it again.
!macro ATM_STOP_SERVICE
  IfFileExists "$INSTDIR\atm.exe" 0 +3
    nsExec::ExecToLog `"$INSTDIR\atm.exe" service stop`
    Pop $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro ATM_STOP_SERVICE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro ATM_STOP_SERVICE
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro ATM_USER_PATH add
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro ATM_USER_PATH remove
!macroend
