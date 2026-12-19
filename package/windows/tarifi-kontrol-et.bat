@echo off
chcp 65001 >nul
rem Bir tarifi derlemeden kontrol eder (hatalari Turkce soyler).
set "PATH=%~dp0motor;%PATH%"
"%~dp0motor\rr.exe" check "%~1"
pause
