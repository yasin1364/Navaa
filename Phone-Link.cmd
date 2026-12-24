@echo off
setlocal
cd /d "%SystemRoot%\System32"
where.exe adb.exe >nul 2>nul
if errorlevel 1 (
  echo Install Android Platform Tools and add its directory to PATH.
  pause
  exit /b 1
)
echo Navaa Link - use a trusted USB connection to a single Android device.
choice /C CD /M "Connect or Disconnect"
if errorlevel 2 (
  adb.exe -d reverse --remove tcp:18762
) else (
  adb.exe -d reverse tcp:18762 tcp:18762
)
if errorlevel 1 (
  echo Check the USB debugging prompt on your phone.
) else (
  echo Done. To pair, open More in Windows and Tools in Navaa Link.
)
pause
