!ifndef OXHORSE_CHECK_APP_FILE
!define OXHORSE_CHECK_APP_FILE
!macroundef CheckIfAppIsRunning
!macro CheckIfAppIsRunning executablePath productName
  !define OxHorseFileCheck ${__LINE__}
  Push $0
  Push $1

  probe_retry_${OxHorseFileCheck}:
  StrCpy $1 0
  ${DoWhile} ${FileExists} "${executablePath}"
    ; OPEN_EXISTING with GENERIC_WRITE | DELETE tests the rights needed to
    ; replace or delete the file without modifying it. Allow other readers.
    System::Call 'kernel32::CreateFileW(w "${executablePath}", i 0x40010000, i 7, p 0, i 3, i 0x80, p 0) p .r0'
    ${If} $0 != -1
      System::Call 'kernel32::CloseHandle(p r0)'
      ${ExitDo}
    ${EndIf}
    ${If} $1 >= 40
      IfSilent probe_failed_${OxHorseFileCheck}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${productName} 的程序文件仍被占用或无法写入。请从托盘退出程序，再点击重试。" IDRETRY probe_retry_${OxHorseFileCheck}
      probe_failed_${OxHorseFileCheck}:
      Pop $1
      Pop $0
      Abort "${productName} 的程序文件仍被占用或无法写入。"
    ${EndIf}
    Sleep 250
    IntOp $1 $1 + 1
  ${Loop}

  Pop $1
  Pop $0
  !undef OxHorseFileCheck
!macroend
!endif
