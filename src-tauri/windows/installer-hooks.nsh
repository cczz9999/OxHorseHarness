; Tauri defines its process check after loading this hooks file.
; Loading the replacement here changes the check at its two call sites.
!macro NSIS_HOOK_PREINSTALL
  !include "${TAURIDIR}\windows\check-app-file.nsh"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !include "${TAURIDIR}\windows\check-app-file.nsh"
!macroend
