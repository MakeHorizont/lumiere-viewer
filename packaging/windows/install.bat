@echo off
chcp 65001 >nul
set "EXE=%~dp0lumiere-native.exe"
if not exist "%EXE%" set "EXE=%~dp0..\..\native\target\release\lumiere-native.exe"
if not exist "%EXE%" (
    echo [ERROR] lumiere-native.exe not found.
    pause
    exit /b 1
)
echo Installing Lumiere Viewer...
"%EXE%" --install
echo Opening Windows Default Apps settings...
"%EXE%" --set-default
echo Done! Select "Lumiere Viewer" in Windows Default Apps for photos.
pause
