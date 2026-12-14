' UltraSpeedReader -- Windows No-Terminal Launcher
' Double-click this file (or a Windows shortcut to it) to launch with no command prompt.

Option Explicit

Dim fso, shell, repoRoot, binPath, altPath
Set fso = CreateObject("Scripting.FileSystemObject")
Set shell = CreateObject("WScript.Shell")

repoRoot = fso.GetParentFolderName(WScript.ScriptFullName)
binPath = fso.BuildPath(repoRoot, "target\release\ultra-speed-reader.exe")
altPath = fso.BuildPath(repoRoot, "src-tauri\target\release\ultra-speed-reader.exe")

If Not fso.FileExists(binPath) Then
    If fso.FileExists(altPath) Then
        binPath = altPath
    Else
        MsgBox "UltraSpeedReader has not been built yet." & vbCrLf & _
               "Please run dependencies\install_windows.bat first.", vbExclamation, "UltraSpeedReader"
        WScript.Quit 1
    End If
End If

' 0 = hide console window, False = do not wait for process exit
shell.Run """" & binPath & """", 0, False
