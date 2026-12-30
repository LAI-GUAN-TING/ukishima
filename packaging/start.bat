@echo off
rem Starts Ukishima, in place of a copy that is running. A new version called ukishima-new.exe takes its place first.
rem Without this window: open ukishima.exe, or ukishima-new.exe to change to that version.
cd /d "%~dp0"
if exist ukishima-new.exe (start "" "%~dp0ukishima-new.exe" --start) else start "" "%~dp0ukishima.exe" --start
