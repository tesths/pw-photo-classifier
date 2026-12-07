@echo off
chcp 65001 >nul
REM ============================================================
REM  打包「班级照片分类器」为 Windows 应用（在 Windows 电脑上运行）
REM  前置：安装 Rust (https://rustup.rs) 和 nsh (见 nsh.dev)
REM  用法：双击 打包windows.bat
REM ============================================================
setlocal
cd /d "%~dp0"

echo ==========================================
echo   打包 班级照片分类器 (Windows)
echo ==========================================

REM 1) 编译并打包（Windows 原生 MSVC，无交叉编译问题）
echo 正在编译（首次约 5-8 分钟）...
nsh package --target windows --icon icon.png
if errorlevel 1 (
  echo [错误] 打包失败
  pause
  exit /b 1
)

REM 2) 找到打包出的目录，把模型拷进去
echo 正在拷入人脸模型...
for /d %%D in (".nsh\out\*") do (
  if exist "%%D\%%~nxD.exe" (
    if not exist "%%D\assets\models\buffalo_l" mkdir "%%D\assets\models\buffalo_l"
    copy /Y "assets\models\buffalo_l\*.onnx" "%%D\assets\models\buffalo_l\"
    echo   模型已拷入 %%D
  )
)

echo.
echo ==========================================
echo   完成！产物在 .nsh\out\ 下
echo   把整个应用文件夹（含 assets 和 .exe）发给老师即可
echo ==========================================
pause
