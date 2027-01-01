; What SnipScrub changes in the installer that Tauri makes (docs/decisions/0036).

!include WinCore.nsh

; It asks nothing: it installs the app and starts it, as soon as its window is there.
!define MUI_CUSTOMFUNCTION_GUIINIT AskNothing

; 0 if the app ran when the installer started
Var AppRan
; 1 if there was an icon on the desktop
Var HadDesktopIcon

; Where the pages are, as Tauri's variables aren't known before that
!macro NSIS_HOOK_PREFINISHPAGE
  Function AskNothing
    StrCpy $PassiveMode 1
    ; Over another version, or the same one. Otherwise it removes that first, and the
    ; user's shortcuts with it.
    ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
      StrCpy $UpdateMode 1
    ${EndIf}
  FunctionEnd
!macroend

; Has the app quit, and waits until nothing uses its files. Tauri's installer has Windows
; find and end whatever uses them. On ARM, that can be Windows itself for a moment, as it
; translates new programs for the processor. Then it fails, or the whole PC stands still.
!macro EndApp
  ; The app listens for this (only_copy.rs).
  System::Call 'kernel32::OpenEvent(i 2, i 0, t "Local\${BUNDLEID}.quit") p .R0' ; 2: to signal
  ${If} $R0 P<> 0
    System::Call 'kernel32::SetEvent(p R0)'
    System::Call 'kernel32::CloseHandle(p R0)'
  ${EndIf}
  ${For} $R0 1 300 ; 30 seconds
    StrCpy $R1 0 ; 1 if a file is in use
    FindFirst $R2 $R3 "$INSTDIR\*"
    ${DoUntil} $R3 == ""
      ; Opens it if nobody else has it open (3: only if it's there).
      System::Call 'kernel32::CreateFile(t "$INSTDIR\$R3", i ${GENERIC_WRITE}, i 0, p 0, i 3, i 0, p 0) p .R4 ?e'
      Pop $R5
      ${If} $R4 P<> ${INVALID_HANDLE_VALUE}
        System::Call 'kernel32::CloseHandle(p R4)'
      ${ElseIf} $R5 = ${ERROR_SHARING_VIOLATION}
      ${AndIf} $R3 != "uninstall.exe"
        StrCpy $R1 1
      ${EndIf}
      FindNext $R2 $R3
    ${Loop}
    FindClose $R2
    ${If} $R1 = 0
      ${Break}
    ${EndIf}
    Sleep 100
  ${Next}
  ClearErrors ; from the last FindNext
!macroend

!macro NSIS_HOOK_PREINSTALL
  nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
  Pop $AppRan
  ${If} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
    StrCpy $HadDesktopIcon 1
  ${EndIf}
  !insertmacro EndApp
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Without its pages, Tauri's installer always makes one. This app starts with Windows.
  ${If} $HadDesktopIcon <> 1
    Delete "$DESKTOP\${PRODUCTNAME}.lnk"
  ${EndIf}

  ${If} ${Silent}
    ; An update that closed the app, as winget does it. Otherwise nothing would be hidden
    ; until the next sign-in.
    ${If} $AppRan = 0
      nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
    ${EndIf}
  ${Else}
    nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
    ; Only the very first start opens the window, which says that the app is on. Starting it
    ; a second time always does.
    nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro EndApp
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; What Windows notes when somebody turns off that the app starts with it
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${PRODUCTNAME}"
  ${EndIf}
!macroend
