' UltraSpeedReader — Windows No-Terminal Launcher
' Double-click this file to launch UltraSpeedReader without opening a command prompt.

Option Explicit

Dim fso, shell, repoRoot, binPath
Set fso = CreateObject("Scripting.FileSystemObject")
Set shell = CreateObject("WScript.Shell")

repoRoot = fso.GetParentFolderName(WScript.ScriptFullName)
binPath = fso.BuildPath(repoRoot, "target\release\ultra-speed-reader.exe")

If Not fso.FileExists(binPath) Then
    MsgBox "UltraSpeedReader has not been built yet." & vbCrLf & _
           "Please run dependencies\install_windows.bat first.", vbExclamation, "UltraSpeedReader"
    WScript.Quit 1
End If

' 0 = hide console window, False = do not wait for process exit
shell.Run """" & binPath & """", 0, False
