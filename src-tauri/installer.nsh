!macro NSIS_HOOK_POSTINSTALL
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AI Usage Monitor"
  ${If} $0 == '"$LOCALAPPDATA\AI Usage Monitor\ai-usage-monitor.exe"'
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AI Usage Monitor"
  ${EndIf}
  ReadRegDWORD $0 HKCU "Software\Quota Ring\Preferences" "StartAtLogin"
  ${If} $0 == "0"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Quota Ring"
  ${Else}
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Quota Ring" '"$INSTDIR\quota-ring.exe"'
  ${EndIf}
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Quota Ring"
!macroend
