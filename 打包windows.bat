@echo off
chcp 65001 >nul
REM ============================================================
REM  一键打包「班级照片分类器」Windows 版
REM  前置：安装 Rust (https://rustup.rs) 和 nsh (irm https://nsh.dev/install.ps1 ^| iex)
REM  用法：双击本文件
REM ============================================================
setlocal
cd /d "%~dp0"

echo ==========================================
echo   打包 班级照片分类器 (Windows)
echo ==========================================

REM 0) 先确保模型存在
if not exist "assets\models\buffalo_s\det_500m.onnx" (
  echo 未找到模型，先下载...
  powershell -ExecutionPolicy Bypass -File "%~dp0下载模型.ps1"
  if errorlevel 1 (
    echo [错误] 模型下载失败，无法继续。
    pause
    exit /b 1
  )
)

REM 1) 编译并打包（Windows 原生 MSVC，无交叉编译问题）
echo 正在编译（首次约 5-10 分钟，请耐心等待）...
nsh package --target windows --icon icon.png
if errorlevel 1 (
  echo [错误] 打包失败
  pause
  exit /b 1
)

REM 2) 找到打包出的应用目录（含 .exe），把模型拷进去
echo 正在拷入人脸模型...
for /d %%D in (".nsh\out\*") do (
  if exist "%%D\*.exe" (
    if not exist "%%D\assets\models\buffalo_s" mkdir "%%D\assets\models\buffalo_s"
    copy /Y "assets\models\buffalo_s\*.onnx" "%%D\assets\models\buffalo_s\" >nul
    echo   模型已拷入 %%D
  )
)

echo.
echo ==========================================
echo   完成！产物在 .nsh\out\ 下
echo   双击里面的 .exe 即可运行；把整个文件夹发给老师即可。
echo ==========================================
pause
