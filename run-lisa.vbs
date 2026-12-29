Option Explicit
Dim shell, fso, folder, exe, env
Set shell = CreateObject("WScript.Shell")
Set fso = CreateObject("Scripting.FileSystemObject")
folder = fso.GetParentFolderName(WScript.ScriptFullName)
exe = folder & "\target\release\lisa.exe"
If Not fso.FileExists(exe) Then
    MsgBox "Сначала один раз запустите run-dev-hidden.vbs, чтобы собрать Lisa.", vbInformation, "Lisa Browser"
    WScript.Quit 1
End If
shell.CurrentDirectory = folder
Set env = shell.Environment("Process")
env("LISA_PROFILE") = shell.ExpandEnvironmentStrings("%LOCALAPPDATA%") & "\LisaBrowser-Dev"
env("LISA_NO_HANDOFF") = "1"
shell.Run """" & exe & """", 1, False
