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

## 三、从源码自己构建（Windows / macOS）

> 下面每一步都可以照抄。**模型已随仓库提供**（`assets/models/buffalo_s.zip`，约 15MB），
> 构建脚本会自动解压，**不需要你另外下载、也能离线构建**。

### 3.1 先装两个工具（只需一次）

**Rust 工具链**（编译器）
- Windows：打开 https://rustup.rs → 下载 `rustup-init.exe` → 双击 → 一路回车默认安装。
  安装时会自动装好 MSVC 构建工具（若提示缺 C++ Build Tools，按提示装「Visual Studio Build Tools」即可）。
- macOS：终端执行
  ```bash
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```
  装完**重开终端**，确认 `cargo --version` 有输出。

**nsh**（打包工具，本项目用的版本是 0.7.2）
- Windows：PowerShell 里执行
  ```powershell
  $env:NSH_VERSION="v0.7.2"; irm https://nsh.dev/install.ps1 | iex
  ```
  装完**重开一个 PowerShell**，确认 `nsh --version` 输出 `0.7.2`。
- macOS：终端执行
  ```bash
  export NSH_VERSION=v0.7.2; curl -fsSL https://nsh.dev/install.sh | sh
  ```
  确认 `~/.local/bin/nsh --version` 输出 `0.7.2`。

### 3.2 拉取代码

```bash
git clone https://github.com/tesths/pw-photo-classifier.git
cd pw-photo-classifier
```

### 3.3 构建

**Windows**（在项目文件夹里）：
- 双击 **`打包windows.bat`**（会自动：解压模型 → 编译 → 打包 → 把模型拷进成品）
- 或者命令行：
  ```powershell
  .\打包windows.bat
  ```
- 产物：`.nsh\out\` 下有个文件夹（里面有 `班级照片分类器.exe` + `assets`），
  整个文件夹就是可分发的成品，双击 exe 即可运行。

**macOS**（在项目文件夹里）：
```bash
chmod +x 打包mac.sh 下载模型.sh
./打包mac.sh
```
- 产物：`.nsh/out/班级照片分类器.app` 和 `.nsh/out/班级照片分类器-macOS.zip`

> 首次构建要编译整个 nsh 渲染引擎，约 5~15 分钟（取决于电脑）。之后就快了。

### 3.4 模型说明（如果自动解压失败）

仓库里 `assets/models/buffalo_s.zip` 就是一个包含两个模型文件的压缩包：
- `det_500m.onnx`（检测）
- `w600k_mbf.onnx`（识别特征）

构建脚本会把它解压到 `assets/models/buffalo_s/`。如果你手动操作，就是把这两个文件放到
`assets/models/buffalo_s/` 目录下即可。备用下载地址（万一仓库包损坏）：
https://github.com/tesths/pw-photo-classifier/releases/download/models/buffalo_s.zip

### 3.5 只跑引擎测试（可选）

不解包 .app、只验证识别效果：
```bash
cargo run --release --bin engine_test -- ci-test-photos
# 应输出：分 2 组、共 10 个（合影进两组）
```

---

## 四、技术原理

- 人脸检测：InsightFace **SCRFD**（`det_500m.onnx`，小模型）
- 人脸特征：InsightFace **ArcFace / MobileFaceNet**（`w600k_mbf.onnx`），512 维
- 对齐：5 点仿射对齐到 112×112（ArcFace 标准）
- 聚类：**DBSCAN**（余弦距离，eps=0.45）
- 推理：**纯 Rust** + ONNX Runtime（`ort` crate，静态链接），无需 Python、无需联网
- HEIC 支持：macOS 用系统 sips、Windows 用 WIC 原生解码
- 界面：nsh（Native Shell）原生 AppKit / Win32 窗口，纯 Rust

**模型仅约 16MB**（buffalo_s），完整成品包约 36MB。

---

## 五、目录结构

```
pw-photo-classifier/
├── nsh.json            应用配置
├── theme.json          主题色
├── Cargo.toml          Rust 依赖
├── icon.png            应用图标
├── assets/models/
│   └── buffalo_s.zip   ★ 人脸模型压缩包（构建时自动解压）
├── src/
│   ├── lib.rs          界面与流程
│   ├── ui.rs           样式组件
│   ├── engine/         纯 Rust 人脸引擎
│   │   ├── mod.rs      入口：扫描/分类/导出
│   │   ├── face.rs     SCRFD 检测解码 + ArcFace 特征 + 5点对齐 + NMS
│   │   ├── cluster.rs  DBSCAN 聚类 + 合影多归
│   │   └── heic.rs     HEIC 解码（平台原生）
│   └── bin/engine_test.rs   引擎冒烟测试
├── ci-test-photos/     测试照片（引擎测试用）
├── 下载模型.bat / .ps1   （Windows）解压模型
├── 下载模型.sh          （macOS）解压模型
├── 打包windows.bat       （Windows）一键构建
├── 打包mac.sh            （macOS）一键构建
└── .github/workflows/   GitHub Actions（推送 tag 自动构建双端并发 Release）
```

---

## 六、常见问题

**Q：`nsh` 命令找不到？**
A：装完 nsh 要**重开终端**（PATH 才生效）。Windows 确认 `%LOCALAPPDATA%\nsh\bin` 在 PATH。

**Q：构建报错找不到模型？**
A：先手动双击 `下载模型.bat`（Windows）或运行 `./下载模型.sh`（macOS），把模型解压好再打包。

**Q：首次打开很慢？**
A：首次加载模型约几秒到半分钟，之后快。

**Q：分错了怎么办？**
A：儿童脸相似度高难免误差，导出后手动合并/调整文件夹即可。参数已内置最优，无需调整。

**Q：隐私？**
A：全程离线，照片和人脸特征都在本机内存处理，不联网、不上传。

---

## 七、已知限制

- 儿童脸跨学期识别准确率会下降，务必人工复核。
- Windows 的 HEIC 依赖系统 HEIF 解码器（Win10/11 一般自带；若是精简系统可能需在微软商店装「HEIF 图像扩展」）。
