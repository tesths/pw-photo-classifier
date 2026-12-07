# 下载人脸模型 buffalo_s（约 15MB）
# 用法（在项目根目录、PowerShell 里运行）：
#   powershell -ExecutionPolicy Bypass -File 下载模型.ps1
# 或直接双击 下载模型.bat
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$dst = "assets\models\buffalo_s"
$need1 = Join-Path $dst "det_500m.onnx"
$need2 = Join-Path $dst "w600k_mbf.onnx"

if ((Test-Path $need1) -and (Test-Path $need2)) {
    Write-Host "模型已存在，无需下载。" -ForegroundColor Green
    exit 0
}

New-Item -ItemType Directory -Force -Path $dst | Out-Null
$zip = Join-Path $env:TEMP "buffalo_s.zip"

# 优先使用仓库自带的模型包（离线可用）
$bundled = "assets\models\buffalo_s.zip"
if ((Test-Path $bundled) -and ((Get-Item $bundled).Length -gt 1000000)) {
    Write-Host "使用仓库自带模型包 $bundled"
    $ext0 = Join-Path $env:TEMP "buffalo_s_bundled"
    if (Test-Path $ext0) { Remove-Item $ext0 -Recurse -Force }
    Expand-Archive -Path $bundled -DestinationPath $ext0 -Force
    $b1 = Get-ChildItem $ext0 -Recurse -Filter "det_500m.onnx" | Select-Object -First 1
    $b2 = Get-ChildItem $ext0 -Recurse -Filter "w600k_mbf.onnx" | Select-Object -First 1
    if ($b1 -and $b2) {
        Copy-Item $b1.FullName $dst -Force
        Copy-Item $b2.FullName $dst -Force
        Remove-Item $ext0 -Recurse -Force -ErrorAction SilentlyContinue
        Write-Host "模型已就绪（来自仓库自带包）：" -ForegroundColor Green
        Get-ChildItem $dst | Select-Object Name, Length
        exit 0
    }
}

# 依次尝试多个源（本仓库 release 最稳，其次 insightface 官方，再次镜像）
$urls = @(
    "https://github.com/tesths/pw-photo-classifier/releases/download/models/buffalo_s.zip",
    "https://github.com/deepinsight/insightface/releases/download/model-zoo/buffalo_s.zip",
    "https://ghproxy.net/https://github.com/deepinsight/insightface/releases/download/model-zoo/buffalo_s.zip"
)

$ok = $false
foreach ($u in $urls) {
    try {
        Write-Host "尝试下载: $u"
        Invoke-WebRequest -Uri $u -OutFile $zip -MaximumRetryCount 3 -RetryIntervalSec 2 -TimeoutSec 300
        if ((Test-Path $zip) -and ((Get-Item $zip).Length -gt 1000000)) { $ok = $true; break }
    } catch {
        Write-Host "  失败: $($_.Exception.Message)" -ForegroundColor Yellow
    }
}

if (-not $ok) {
    Write-Host "`n[错误] 自动下载失败。请手动下载：" -ForegroundColor Red
    Write-Host "  https://github.com/tesths/pw-photo-classifier/releases/download/models/buffalo_s.zip"
    Write-Host "  解压后把 det_500m.onnx 和 w600k_mbf.onnx 放到: $dst\"
    exit 1
}

Write-Host "解压中..."
$ext = Join-Path $env:TEMP "buffalo_s_x"
if (Test-Path $ext) { Remove-Item $ext -Recurse -Force }
Expand-Archive -Path $zip -DestinationPath $ext -Force

# 递归找到模型文件（可能在根或子目录），拷到目标
$f1 = Get-ChildItem $ext -Recurse -Filter "det_500m.onnx" | Select-Object -First 1
$f2 = Get-ChildItem $ext -Recurse -Filter "w600k_mbf.onnx" | Select-Object -First 1
if ($f1 -and $f2) {
    Copy-Item $f1.FullName $dst -Force
    Copy-Item $f2.FullName $dst -Force
    Remove-Item $zip -Force -ErrorAction SilentlyContinue
    Remove-Item $ext -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "`n模型已就绪：" -ForegroundColor Green
    Get-ChildItem $dst | Select-Object Name, Length
} else {
    Write-Host "[错误] 解压后找不到模型文件" -ForegroundColor Red
    exit 1
}
