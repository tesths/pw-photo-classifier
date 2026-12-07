# 班级照片分类器 · 桌面客户端

给班主任用的**本地离线**照片分类工具：把班级孩子的照片自动按人分到各自文件夹（合影自动进每个孩子的文件夹），方便期末做成长视频。全程本机处理，不联网、不上传。

---

## 一、直接使用（老师们）

### macOS
1. 解压 `班级照片分类器-macOS.zip`，得到 `班级照片分类器.app`。
2. 双击打开。
   - 如果提示"无法打开，因为来自身份不明的开发者"：右键点 App →「打开」→ 再点「打开」即可（只需一次）。
3. 打开后：
   - **把照片文件夹直接拖进窗口**，或点「选择照片文件夹」选一个目录。
   - 自动开始分类（首次加载模型约几秒到半分钟，耐心等）。
   - 分好后，界面里能看到每个孩子的分组和照片缩略图。
   - 给每组改成孩子名字（也可以不改，导出后再改文件夹名）。
   - 点「导出到文件夹」，结果会生成在照片目录旁边的 `xxx_分类结果` 文件夹里，一人一个文件夹。

### Windows
1. 拿到 `打包windows.bat` 打出来的应用文件夹，双击里面的 `.exe`。
2. 其余操作与 macOS 相同。

### 说明
- **没有参数要调**：内部已固定最合适的参数。
- **合影多归**：一张合影里有几个孩子，就自动放进几个孩子的文件夹（原照片不动，用硬链接不占双倍空间）。
- **待确认**：只出现一次或没认清楚的照片，会单独归到「待确认」，请人工看。
- **儿童脸提醒**：同一孩子跨学期变化大、彼此又像，分组后**请人工看一遍**再导出。

---

## 二、技术原理

- 人脸检测：InsightFace **SCRFD**（`det_10g.onnx`）
- 人脸特征：InsightFace **ArcFace**（`w600k_r50.onnx`），512 维
- 对齐：5 点仿射对齐到 112×112（ArcFace 标准）
- 聚类：**DBSCAN**（余弦距离，eps=0.45）
- 推理：**纯 Rust** + ONNX Runtime（`ort` crate，静态链接），无需 Python、无需联网
- 界面：nsh（Native Shell）原生 AppKit / Win32 窗口，纯 Rust

**关键点**：不用训练模型，全部是预训练模型推理 + 无监督聚类。效果与 Python 版 InsightFace 逐张对拍一致。

---

## 三、开发与打包

### 目录结构
```
客户端/
├── nsh.json          # 应用配置（名称/图标/能力/窗口）
├── theme.json        # 主题色（品牌蓝绿）
├── Cargo.toml        # Rust 依赖（nsh + ort + image + ndarray）
├── icon.png          # 应用图标
├── assets/models/buffalo_l/   # 人脸模型（det_10g + w600k_r50，约 190MB）
├── src/
│   ├── lib.rs        # 界面与流程（首页/进度/结果/导出）
│   ├── ui.rs         # 样式组件
│   └── engine/       # 纯 Rust 人脸引擎
│       ├── mod.rs    # 入口：扫描/分类/导出
│       ├── face.rs   # SCRFD 检测解码 + ArcFace 特征 + 5点对齐 + NMS
│       └── cluster.rs # DBSCAN 聚类 + 合影多归
├── 打包mac.sh        # macOS 一键打包
└── 打包windows.bat   # Windows 一键打包
```

### 开发运行
```bash
# 需要：Rust 工具链 (rustup) + nsh (见 nsh.dev)
nsh run                          # 开发宿主运行（热重载）
nsh check                        # 类型检查
cargo check --bin nsh-app-app    # Rust 编译检查
```

### 打包
```bash
# macOS（本机）：
./打包mac.sh
# 产出：.nsh/out/班级照片分类器.app  +  .nsh/out/班级照片分类器-macOS.zip

# Windows（在 Windows 电脑上）：
打包windows.bat
# 产出：.nsh/out/ 下的应用文件夹（含 .exe + assets 模型）
```

> 注：`nsh package` 不会自动把 `assets/models` 打进包里，所以打包脚本会**手动把模型拷进 `Contents/Resources/assets/models/buffalo_l/`**（mac）或应用目录的 `assets/models/buffalo_l/`（Windows），然后重新签名。App 运行时会自动在这些位置找模型。

### 引擎单元验证
```bash
# 对测试照片跑检测+特征+聚类，打印分组（与 Python 版对拍）
cargo run --release --bin engine_test -- /path/to/photos
```

---

## 四、常见问题

**Q：首次打开很慢？**
A：第一次要加载约 190MB 的人脸模型（约 5-30 秒，取决于电脑）。之后就快了。

**Q：分错了怎么办？**
A：儿童脸相似度高，难免有误差。可以在界面里把同一孩子被拆开的组手动合并（当前版本导出后改文件夹合并即可）。参数已内置最优，无需调整。

**Q：能发给别的老师吗？**
A：可以。mac 版直接分享 .zip；Windows 版分享打包出的应用文件夹。都是自包含的，对方无需装任何东西。

**Q：隐私？**
A：全程离线，照片和人脸特征都在本机内存处理，不联网、不上传。用完导出后可清理。

---

## 五、已知限制

- **Windows 版打包需在 Windows 电脑上进行**：在 macOS 上交叉编译到 Windows 时，`ort` 的预编译 ONNX Runtime 静态库与 cargo-xwin 的 CRT 约定冲突（lld-link 无法解析 ucrt 符号）。在 Windows 原生 MSVC 环境打包无此问题。代码是完全跨平台的，无需改动。
- 儿童脸跨学期识别准确率会下降，务必人工复核。
