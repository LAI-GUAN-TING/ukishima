@echo off
rem Quits Ukishima and takes back everything it wrote outside this folder. It asks before it does so.
start "" "%~dp0ukishima.exe" --uninstall
