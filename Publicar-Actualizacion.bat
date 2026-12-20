@echo off
setlocal
cd /d "%~dp0"
where pwsh.exe >nul 2>&1
if errorlevel 1 (
 echo Se requiere PowerShell 7.
 pause
 exit /b 1
)
pwsh.exe -NoProfile -File "%~dp0Update\Publicar.ps1" %*
set "result=%errorlevel%"
if not "%result%"=="0" echo Proceso interrumpido. Revisa el mensaje anterior.
if "%~1"=="" pause
exit /b %result%
