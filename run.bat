@echo off
cd /d "%~dp0"
set CARGO_HOME=E:\cargo-home
set CARGO_TARGET_DIR=%~dp0target
set PATH=C:\Users\saumy\scoop\apps\mingw-winlibs-ucrt\current\bin;%PATH%
cargo build --release
if errorlevel 1 (
  echo Build failed.
  pause
  exit /b 1
)
if exist "%~dp0target\release\azure-coach.exe" (
  start "" "%~dp0target\release\azure-coach.exe"
) else (
  echo Build failed.
  pause
)
