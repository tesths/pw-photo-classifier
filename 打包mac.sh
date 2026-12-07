#!/bin/bash
# ============================================================
#  一键打包「班级照片分类器」macOS 版
#  前置：Rust (https://rustup.rs) + nsh (curl -fsSL https://nsh.dev/install.sh | sh)
#  用法：./打包mac.sh
# ============================================================
set -e
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

echo "=========================================="
echo "  打包 班级照片分类器 (macOS)"
echo "=========================================="

# 0) 确保模型存在，否则下载
if [ ! -f "assets/models/buffalo_s/det_500m.onnx" ]; then
  echo "→ 未找到模型，先下载..."
  bash ./下载模型.sh
fi

# 1) 编译并打包
echo "→ 编译并打包 .app ..."
nsh package --target macos --icon icon.png

APP=".nsh/out/班级照片分类器.app"

# 2) 拷模型进 .app（nsh 不会自动打包 assets）
echo "→ 拷入人脸模型..."
rm -rf "$APP/Contents/Resources/assets"
mkdir -p "$APP/Contents/Resources/assets/models/buffalo_s"
cp assets/models/buffalo_s/*.onnx "$APP/Contents/Resources/assets/models/buffalo_s/"

# 3) ad-hoc 签名
echo "→ 签名..."
codesign --force --deep --sign - "$APP"

# 4) 打 zip
echo "→ 打包成 zip ..."
ditto -c -k --sequesterRsrc --keepParent "$APP" ".nsh/out/班级照片分类器-macOS.zip"

echo ""
echo "✅ 完成！"
echo "   App： $APP"
echo "   Zip： .nsh/out/班级照片分类器-macOS.zip"
echo "   大小：$(du -sh "$APP" | cut -f1)"
