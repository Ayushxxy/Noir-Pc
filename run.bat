@echo off
title NOIR
cd /d "%~dp0"

set "APP_DIR=%~dp0"
set "NOIR_EXE=%APP_DIR%noir.exe"
set "NOIR_ICO=%APP_DIR%noir.ico"
set "HASH_FILE=%APP_DIR%.noir_build.hash"
set "NEED_PATH_REFRESH=0"

:: 1) Auto-install missing tools (skip Rust if noir.exe already present)
if exist "%NOIR_EXE%" goto :CHECK_MPV
where cargo >nul 2>nul
if not errorlevel 1 goto :CHECK_MPV
echo [*] Installing Rust...
winget install Rustlang.Rustup -e --accept-source-agreements --accept-package-agreements
set "NEED_PATH_REFRESH=1"

:CHECK_MPV
if exist "%APP_DIR%mpv.exe" goto :CHECK_YTDLP
where mpv >nul 2>nul
if not errorlevel 1 goto :CHECK_YTDLP
echo [*] Installing mpv...
winget install shinchiro.mpv -e --accept-source-agreements --accept-package-agreements
set "NEED_PATH_REFRESH=1"

:CHECK_YTDLP
if exist "%APP_DIR%yt-dlp.exe" goto :CHECK_FFMPEG
where yt-dlp >nul 2>nul
if not errorlevel 1 goto :CHECK_FFMPEG
echo [*] Installing yt-dlp...
winget install yt-dlp.yt-dlp -e --accept-source-agreements --accept-package-agreements
set "NEED_PATH_REFRESH=1"

:CHECK_FFMPEG
if exist "%APP_DIR%ffmpeg.exe" goto :DO_PATH_REFRESH
where ffmpeg >nul 2>nul
if not errorlevel 1 goto :DO_PATH_REFRESH
echo [*] Installing ffmpeg...
winget install Gyan.FFmpeg -e --accept-source-agreements --accept-package-agreements
set "NEED_PATH_REFRESH=1"

:DO_PATH_REFRESH
if "%NEED_PATH_REFRESH%"=="0" goto :CHECK_BUILD
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

:CHECK_BUILD
if not exist "%APP_DIR%src\main.rs" goto :SETUP_SHIM
if not exist "%NOIR_EXE%" goto :DO_BUILD
if not exist "%HASH_FILE%" goto :DO_BUILD
powershell -NoProfile -ExecutionPolicy Bypass -Command "$h=(Get-ChildItem -Path 'src\*.rs','Cargo.toml' -ErrorAction SilentlyContinue | Sort-Object Name | ForEach-Object {(Get-FileHash $_.FullName -Algorithm SHA256).Hash}) -join ''; $o=''; if(Test-Path '.noir_build.hash'){$o=(Get-Content -Raw '.noir_build.hash').Trim()}; if($h -and $h -eq $o){exit 0}else{exit 1}"
if errorlevel 1 goto :DO_BUILD
goto :SETUP_SHIM

:DO_BUILD
echo [*] Building NOIR - your taste.db stays untouched...
taskkill /F /IM noir.exe >nul 2>nul
taskkill /F /IM mpv.exe >nul 2>nul
del /f /q "target\release\noir.exe" >nul 2>nul
powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-ChildItem -Path 'src\*.rs','Cargo.toml' -ErrorAction SilentlyContinue | ForEach-Object { $_.LastWriteTime = Get-Date }"
cargo build --release
if errorlevel 1 goto :BUILD_FAIL
copy /Y "target\release\noir.exe" "%NOIR_EXE%" >nul
if errorlevel 1 goto :COPY_FAIL
powershell -NoProfile -ExecutionPolicy Bypass -Command "$h=(Get-ChildItem -Path 'src\*.rs','Cargo.toml' -ErrorAction SilentlyContinue | Sort-Object Name | ForEach-Object {(Get-FileHash $_.FullName -Algorithm SHA256).Hash}) -join ''; Set-Content -Path '.noir_build.hash' -Value $h -NoNewline"
echo [OK] Build complete!
goto :SETUP_SHIM

:BUILD_FAIL
echo.
echo [BUILD FAILED] Old exe NOT launched. Copy the error above and send it!
pause
exit /b 1

:COPY_FAIL
echo.
echo [COPY FAILED] Close NOIR and try again.
pause
exit /b 1

:SETUP_SHIM
set "SHIM_DIR=%USERPROFILE%\.local\bin"
if not exist "%SHIM_DIR%" mkdir "%SHIM_DIR%" >nul 2>nul
>"%SHIM_DIR%\ayu-noir.cmd" echo @echo off
>>"%SHIM_DIR%\ayu-noir.cmd" echo "%NOIR_EXE%" %%*
powershell -NoProfile -ExecutionPolicy Bypass -Command "$d='%SHIM_DIR%'; $u=[Environment]::GetEnvironmentVariable('Path','User'); if(-not $u){$u=''}; if(($u -split ';') -notcontains $d){[Environment]::SetEnvironmentVariable('Path',($u.TrimEnd(';')+';'+$d).TrimStart(';'),'User')}"

:: Silent background yt-dlp auto-update
if exist "%APP_DIR%yt-dlp.exe" start "" /b "%APP_DIR%yt-dlp.exe" -U >nul 2>nul

:: Launch NOIR
"%NOIR_EXE%"
