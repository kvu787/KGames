@echo off
rem Runs HumanRun.ps1, which builds SpinningCarTest2 and runs it on the primary display.
rem If the test can't run, like without G-SYNC, this window stays open to say why
rem until a key is pressed.
setlocal
pwsh -NoProfile -ExecutionPolicy Bypass -File "%~dp0HumanRun.ps1" %*
set code=%ERRORLEVEL%
if not "%code%"=="0" pause
exit /b %code%
