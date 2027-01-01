; What SnipScrub changes in the installer that Tauri makes (docs/decisions/0036).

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

!macro NSIS_HOOK_PREINSTALL
  nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
  Pop $AppRan
  ${If} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
    StrCpy $HadDesktopIcon 1
  ${EndIf}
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

!macro NSIS_HOOK_POSTUNINSTALL
  ; What Windows notes when somebody turns off that the app starts with it
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${PRODUCTNAME}"
  ${EndIf}
!macroend
