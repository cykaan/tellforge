@echo off
chcp 65001 >nul
rem Rustreal: bir tarif dosyasindan (recipe.toml) oyun derler ve acar.
rem Kullanim: oyun-derle.bat kaynak\oyunlar\mahalle\recipe.toml
rem Haritayi Fl0wers, karakter hareketlerini kimilti, esyalari Sculta-TR yapar.
setlocal
set "KOK=%~dp0"
set "PATH=%KOK%motor;%PATH%"
if "%~1"=="" (
  echo Kullanim: oyun-derle.bat ^<tarif.toml^>
  echo Ornek:    oyun-derle.bat kaynak\oyunlar\mahalle\recipe.toml
  echo Kilavuz:  kaynak\oyunlar\KILAVUZ.md
  pause
  exit /b 1
)
set "AD=%~n1"
for %%I in ("%~dp1.") do set "AD=%%~nxI"
set "CIKTI=%KOK%kendi-oyunlarim\%AD%"
"%KOK%motor\rr.exe" build "%~1" -o "%CIKTI%" --player "%KOK%motor\oynatici\wgpu"
if errorlevel 1 (
  echo.
  echo Derlenemedi. Yukaridaki mesaja bak.
  pause
  exit /b 1
)
echo.
echo Hazir: %CIKTI%
"%KOK%Rustreal.exe" "%CIKTI%"
