@echo off
rem Double-click to build and install MaskLab for this Windows user.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0windows.ps1" %*
pause
