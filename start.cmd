@echo off
rem Starts Sansqrit Chip on Windows: builds it when needed and opens it in the browser.
rem   start.cmd         start (or double-click)
rem   start.cmd icon    add an icon to the desktop
rem Anything else is passed on, for example: start.cmd --port 9000
setlocal
title Sansqrit Chip
set "ROOT=%~dp0"
set "EXE=%ROOT%target\release\sansqrit-chip.exe"
if /i "%~1"=="icon" goto icon

where cargo >nul 2>nul || set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if errorlevel 1 goto nocargo
if not exist "%EXE%" echo Building Sansqrit Chip. The first time takes a few minutes.
pushd "%ROOT%"
cargo build --release --quiet -p chip-cli
set "BUILT=%ERRORLEVEL%"
popd
if "%BUILT%"=="0" goto run
if not exist "%EXE%" goto nobuild
echo The build failed or the program is already open, so the version built earlier is used.
goto run

:nobuild
echo The build failed. The messages above say why. Rust on Windows also needs the Visual Studio C++ build tools.
goto failed

:nocargo
if exist "%EXE%" goto run
echo Rust is needed to build this program. Install it from https://rustup.rs and run this file again.
goto failed

:run
"%EXE%" serve --open --data "%ROOT%projects" %*
if errorlevel 1 goto failed
exit /b 0

:icon
powershell -NoProfile -ExecutionPolicy Bypass -Command "$p = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Sansqrit Chip.lnk'; $s = (New-Object -ComObject WScript.Shell).CreateShortcut($p); $s.TargetPath = $env:ROOT + 'start.cmd'; $s.WorkingDirectory = $env:ROOT; $s.IconLocation = $env:ROOT + 'assets\icon.ico'; $s.Description = 'Design and emulate quantum chips'; $s.Save(); 'Added: ' + $p"
if errorlevel 1 goto failed
exit /b 0

:failed
rem keep the window open after a double-click so that the message can be read
if not defined SANSQRIT_NO_PAUSE pause
exit /b 1
