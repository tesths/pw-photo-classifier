#!/bin/bash
# ============================================================
# 打包「班级照片分类器」为 macOS .app + 可分发的 zip
# 在 macOS 上运行本脚本即可。
# 用法：./打包mac.sh
# ============================================================
set -e
cd "$(dirname "$0")"

# 需要 Rust 工具链
export PATH="$HOME/.cargo/bin:$PATH"

echo "=========================================="
echo "  打包 班级照片分类器 (macOS)"
echo "=========================================="

APP=".nsh/out/班级照片分类器.app"

# 1) 编译并打包（release 优化，首次约 2 分钟）
echo "→ 编译并打包 .app ..."
nsh package --target macos --icon icon.png

# 2) 把 600MB 人脸模型拷进 .app（nsh 不会自动打包模型，需手动放入 Resources）
echo "→ 拷入人脸模型（约 190MB，可离线运行）..."
rm -rf "$APP/Contents/Resources/assets"
mkdir -p "$APP/Contents/Resources/assets/models/buffalo_l"
cp assets/models/buffalo_l/*.onnx "$APP/Contents/Resources/assets/models/buffalo_l/"

# 3) ad-hoc 签名（改过包内容必须重新签名，否则无法启动）
echo "→ ad-hoc 签名..."
codesign --force --deep --sign - "$APP"

# 4) 打成可分发的 zip（保留 .app 结构）
echo "→ 打包成 zip ..."
ditto -c -k --sequesterRsrc --keepParent "$APP" ".nsh/out/班级照片分类器-macOS.zip"

echo ""
echo "✅ 打包完成！"
echo "   App：  $APP"
echo "   Zip：  .nsh/out/班级照片分类器-macOS.zip"
echo "   大小： $(du -sh "$APP" | cut -f1)"
echo ""
echo "分发方式：把 .zip 发给老师，解压后双击「班级照片分类器.app」即可。"
echo "（首次打开若提示「未验证的开发者」，右键 → 打开 → 打开）"
