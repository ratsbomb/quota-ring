!macro NSIS_HOOK_POSTINSTALL
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AI Usage Monitor"
  ${If} $0 == '"$LOCALAPPDATA\AI Usage Monitor\ai-usage-monitor.exe"'
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AI Usage Monitor"
  ${EndIf}
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Quota Ring" '"$INSTDIR\quota-ring.exe"'
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Quota Ring"
!macroend
