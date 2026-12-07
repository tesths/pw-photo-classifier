#!/bin/bash
# 下载人脸模型 buffalo_s（约 15MB）到 assets/models/buffalo_s/
# 用法：./下载模型.sh  或  bash 下载模型.sh
set -e
cd "$(dirname "$0")"

DST="assets/models/buffalo_s"

if [ -f "$DST/det_500m.onnx" ] && [ -f "$DST/w600k_mbf.onnx" ]; then
  echo "模型已存在，无需下载。"
  exit 0
fi

mkdir -p "$DST"
ZIP="/tmp/buffalo_s.zip"

# 优先使用仓库自带的模型包（离线可用）
if [ -f "assets/models/buffalo_s.zip" ] && [ "$(stat -f%z assets/models/buffalo_s.zip 2>/dev/null || stat -c%s assets/models/buffalo_s.zip 2>/dev/null)" -gt 1000000 ]; then
  echo "使用仓库自带模型包 assets/models/buffalo_s.zip"
  rm -rf /tmp/buffalo_s_bundled && mkdir -p /tmp/buffalo_s_bundled
  unzip -o "assets/models/buffalo_s.zip" -d /tmp/buffalo_s_bundled >/dev/null
  F1=$(find /tmp/buffalo_s_bundled -name det_500m.onnx | head -1)
  F2=$(find /tmp/buffalo_s_bundled -name w600k_mbf.onnx | head -1)
  if [ -n "$F1" ] && [ -n "$F2" ]; then
    cp "$F1" "$DST/"; cp "$F2" "$DST/"
    rm -rf /tmp/buffalo_s_bundled
    echo "✅ 模型已就绪（来自仓库自带包）："; ls -la "$DST"; exit 0
  fi
fi

URLS=(
  "https://github.com/tesths/pw-photo-classifier/releases/download/models/buffalo_s.zip"
  "https://github.com/deepinsight/insightface/releases/download/model-zoo/buffalo_s.zip"
  "https://ghproxy.net/https://github.com/deepinsight/insightface/releases/download/model-zoo/buffalo_s.zip"
)

ok=0
for u in "${URLS[@]}"; do
  echo "尝试下载: $u"
  if curl -fL --retry 3 --retry-delay 2 -o "$ZIP" "$u" --max-time 300; then
    if [ -f "$ZIP" ] && [ "$(stat -f%z "$ZIP" 2>/dev/null || stat -c%s "$ZIP" 2>/dev/null)" -gt 1000000 ]; then
      ok=1; break
    fi
  fi
done

if [ "$ok" -ne 1 ]; then
  echo "[错误] 自动下载失败。请手动下载："
  echo "  https://github.com/tesths/pw-photo-classifier/releases/download/models/buffalo_s.zip"
  echo "  解压后把 det_500m.onnx 和 w600k_mbf.onnx 放到: $DST/"
  exit 1
fi

echo "解压中..."
rm -rf /tmp/buffalo_s_x && mkdir -p /tmp/buffalo_s_x
unzip -o "$ZIP" -d /tmp/buffalo_s_x >/dev/null
# 递归找模型文件
F1=$(find /tmp/buffalo_s_x -name det_500m.onnx | head -1)
F2=$(find /tmp/buffalo_s_x -name w600k_mbf.onnx | head -1)
if [ -n "$F1" ] && [ -n "$F2" ]; then
  cp "$F1" "$DST/"
  cp "$F2" "$DST/"
  rm -rf "$ZIP" /tmp/buffalo_s_x
  echo "✅ 模型已就绪："
  ls -la "$DST"
else
  echo "[错误] 解压后找不到模型文件"
  exit 1
fi
