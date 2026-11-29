@echo off
set "PYTHONPATH=%~dp0;%PYTHONPATH%"
where pythonw >nul 2>&1
if %ERRORLEVEL%==0 (
    if "%~1"=="" (
        start "" pythonw -m lumiere
    ) else (
        start "" pythonw -m lumiere "%~1"
    )
) else (
    if "%~1"=="" (
        python -m lumiere
    ) else (
        python -m lumiere "%~1"
    )
)
