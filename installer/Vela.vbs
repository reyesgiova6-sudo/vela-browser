' Vela - lanzador local para equipos donde Smart App Control bloquea Vela.exe.
' Ejecuta Vela-host.py con Python (firmado por Python Software Foundation),
' que carga vela.dll (el mismo motor Rust de Vela).
' Este archivo se mantiene en ASCII puro para que Windows Script Host lo lea
' igual en cualquier idioma del sistema.
Option Explicit

Function FindOnPath(fso, sh, exeName)
  Dim pathVar, parts, i, candidate
  pathVar = sh.ExpandEnvironmentStrings("%PATH%")
  parts = Split(pathVar, ";")
  For i = 0 To UBound(parts)
    candidate = Trim(parts(i))
    If Len(candidate) > 0 Then
      candidate = Replace(candidate, """", "")
      If Right(candidate, 1) <> "\" Then candidate = candidate & "\"
      If fso.FileExists(candidate & exeName) Then
        FindOnPath = candidate & exeName
        Exit Function
      End If
    End If
  Next
  FindOnPath = ""
End Function

Function FindPythonIn(fso, baseDir)
  Dim folder, child, candidate, found
  found = ""
  If Not fso.FolderExists(baseDir) Then
    FindPythonIn = ""
    Exit Function
  End If
  Set folder = fso.GetFolder(baseDir)
  For Each child In folder.SubFolders
    candidate = fso.BuildPath(child.Path, "pythonw.exe")
    If fso.FileExists(candidate) Then found = candidate
  Next
  FindPythonIn = found
End Function

Function FindPythonw(fso, sh)
  Dim py, roots, j
  py = ""
  ' 1) Python instalado por el usuario (python.org, instalador normal)
  py = FindPythonIn(fso, sh.ExpandEnvironmentStrings("%LOCALAPPDATA%\Programs\Python"))
  ' 2) Python para todos los usuarios
  If py = "" Then
    roots = Array(sh.ExpandEnvironmentStrings("%ProgramFiles%"), sh.ExpandEnvironmentStrings("%ProgramFiles(x86)%"))
    For j = 0 To UBound(roots)
      If py = "" Then py = FindPythonIn(fso, fso.BuildPath(roots(j), "Python"))
    Next
  End If
  ' 3) Python en el PATH
  If py = "" Then py = FindOnPath(fso, sh, "pythonw.exe")
  ' 4) Lanzador pyw.exe (py launcher) si esta en el PATH
  If py = "" Then py = FindOnPath(fso, sh, "pyw.exe")
  FindPythonw = py
End Function

Dim fso, sh, here, hostPy, py, cmd, args, i
Set fso = CreateObject("Scripting.FileSystemObject")
Set sh = CreateObject("WScript.Shell")
here = fso.GetParentFolderName(WScript.ScriptFullName)
hostPy = fso.BuildPath(here, "Vela-host.py")
If Not fso.FileExists(hostPy) Then
  MsgBox "No se encontro Vela-host.py en " & here & ". Vuelve a instalar Vela.", vbExclamation, "Vela"
  WScript.Quit 1
End If
py = FindPythonw(fso, sh)
If py = "" Then
  MsgBox "Vela usa un lanzador local para equipos con Smart App Control y necesita Python 3." & vbCrLf & vbCrLf & _
         "Instala Python 3 desde https://www.python.org/downloads/ y vuelve a abrir Vela." & vbCrLf & vbCrLf & _
         "En equipos sin Smart App Control usa el instalador normal Vela-windows-x64.msi.", vbExclamation, "Vela"
  WScript.Quit 1
End If
cmd = """" & py & """ """ & hostPy & """"
Set args = WScript.Arguments
For i = 0 To args.Count - 1
  cmd = cmd & " """ & Replace(args(i), """", """""") & """"
Next
sh.Run cmd, 0, False
