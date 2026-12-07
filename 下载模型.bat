@echo off
chcp 65001 >nul
REM 下载人脸模型 buffalo_s（双击运行）
cd /d "%~dp0"
powershell -ExecutionPolicy Bypass -File "%~dp0下载模型.ps1"
pause
