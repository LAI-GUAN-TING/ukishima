@echo off
rem Closes what is running, puts a new version in place if there is one, and starts Ukishima.
cd /d "%~dp0"
if exist ukishima.exe start "" /wait ukishima.exe --quit
timeout /t 3 /nobreak >nul
if exist ukishima-old.exe del ukishima-old.exe
if not exist ukishima-new.exe goto go
rem The old file may still be in use. Windows lets it be renamed even then.
if exist ukishima.exe ren ukishima.exe ukishima-old.exe
ren ukishima-new.exe ukishima.exe
:go
start "" "%~dp0ukishima.exe"
