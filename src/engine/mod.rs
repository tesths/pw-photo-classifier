//! 人脸引擎的统一入口：扫描目录、提取特征、聚类、组织结果。
pub mod cluster;
pub mod heic;
pub mod face;

use std::path::{Path, PathBuf};


pub use cluster::{FaceItem, Grouping};
pub use face::Engine;

const IMG_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff", "heic", "heif"];

/// 一张图处理后的人脸
pub struct ImageFaces {
    pub image_path: PathBuf,
    pub faces: Vec<face::Face>,
}

/// 完整分类结果，供界面展示
pub struct ClassifyResult {
    pub images: Vec<PathBuf>,      // 所有图片路径
    pub image_faces: Vec<ImageFaces>,
    pub items: Vec<FaceItem>,      // 所有脸 + 特征
    pub labels: Vec<i32>,
    pub groups: Vec<Vec<usize>>,   // 每个孩子：包含的图片索引
    pub noise_images: Vec<usize>,  // 待确认
}

/// 固定的"最优参数"（界面不暴露）
pub const EPS: f32 = 0.45;
pub const MIN_SAMPLES: usize = 2;

/// 列出目录下所有图片（递归）
pub fn list_images(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                    if IMG_EXTS.contains(&ext.to_lowercase().as_str()) {
                        out.push(p);
                    }
                }
            }
        }
    }
    walk(dir, &mut out);
    out.sort();
    out
}

/// 加载图片（含 HEIC 支持通过 image crate 的 feature，失败返回 None）
pub fn load_image(path: &Path) -> Option<image::DynamicImage> {
    // 普通格式走 image crate；HEIC/HEIF 走平台原生解码
    if let Ok(img) = image::open(path) {
        return Some(img);
    }
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    if ext == "heic" || ext == "heif" {
        if let Some(rgb) = heic::decode_heic(path) {
            return Some(image::DynamicImage::ImageRgb8(rgb));
        }
    }
    None
}

/// 扫描并分类。progress 回调 (阶段, 已完成, 总数)。
pub fn classify(
    engine: &Engine,
    dir: &Path,
    mut progress: impl FnMut(&str, usize, usize),
) -> Result<ClassifyResult, String> {
    let images = list_images(dir);
    if images.is_empty() {
        return Err("这个文件夹里没有找到照片".to_string());
    }
    let total = images.len();

    // 阶段1: 检测（串行；ONNX 会话本身加锁，串行最稳）
    progress("正在识别照片中的人脸", 0, total);
    let mut detected: Vec<(usize, Vec<face::Face>)> = Vec::with_capacity(images.len());
    for (i, p) in images.iter().enumerate() {
        let faces = match load_image(p) {
            Some(img) => engine.detect(&img).unwrap_or_default(),
            None => Vec::new(),
        };
        detected.push((i, faces));
        progress("正在识别照片中的人脸", i + 1, total);
    }

    // 阶段2: 特征提取（对每张脸）
    let face_count: usize = detected.iter().map(|(_, f)| f.len()).sum();
    progress("正在提取人脸特征", 0, face_count);
    let mut items: Vec<FaceItem> = Vec::new();
    let mut image_faces: Vec<ImageFaces> = images
        .iter()
        .map(|p| ImageFaces { image_path: p.clone(), faces: Vec::new() })
        .collect();
    let mut done_faces = 0usize;

    for (img_idx, faces) in &detected {
        if faces.is_empty() { continue; }
        let img = match load_image(&images[*img_idx]) { Some(i) => i, None => continue };
        for f in faces {
            if let Ok(emb) = engine.embed(&img, f) {
                items.push(FaceItem { image_idx: *img_idx, embedding: emb, score: f.score });
                image_faces[*img_idx].faces.push(f.clone());
            }
            done_faces += 1;
            if done_faces % 5 == 0 || done_faces == face_count {
                progress("正在提取人脸特征", done_faces, face_count);
            }
        }
    }

    if items.is_empty() {
        return Err("没有从照片里识别到清晰的人脸，请换一批更清晰的照片试试".to_string());
    }

    // 阶段3: 聚类
    progress("正在把同一个人的照片分到一组", 0, 1);
    let res = cluster::dbscan_cosine(&items, EPS, MIN_SAMPLES);
    let grouping = cluster::group_by_cluster(&items, &res);

    // 按照片数从多到少排序簇
    let mut groups_vec: Vec<Vec<usize>> = grouping.groups.into_values().collect();
    groups_vec.sort_by(|a, b| b.len().cmp(&a.len()));
    progress("完成", 1, 1);

    Ok(ClassifyResult {
        images,
        image_faces,
        items,
        labels: res.labels,
        groups: groups_vec,
        noise_images: grouping.noise_images,
    })
}

/// 导出：每个孩子一个文件夹，合影复制（硬链接优先）到多个文件夹
pub fn export(
    result: &ClassifyResult,
    out_dir: &Path,
    names: &[String],
) -> Result<Vec<(String, usize)>, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut summary = Vec::new();
    for (gi, group) in result.groups.iter().enumerate() {
        let name = names
            .get(gi)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("孩子{}", gi + 1));
        let safe = sanitize(&name);
        let mut folder = out_dir.join(&safe);
        // 重名文件夹加后缀
        let mut k = 2;
        while folder.exists() {
            folder = out_dir.join(format!("{}_{}", safe, k));
            k += 1;
        }
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let mut n = 0;
        for &img_idx in group {
            let src = &result.images[img_idx];
            if let Some(fname) = src.file_name() {
                let dst = unique_dst(&folder, fname);
                if link_or_copy(src, &dst).is_ok() { n += 1; }
            }
        }
        summary.push((name, n));
    }
    // 待确认
    if !result.noise_images.is_empty() {
        let folder = out_dir.join("待确认");
        std::fs::create_dir_all(&folder).ok();
        for &img_idx in &result.noise_images {
            let src = &result.images[img_idx];
            if let Some(fname) = src.file_name() {
                let dst = unique_dst(&folder, fname);
                let _ = link_or_copy(src, &dst);
            }
        }
    }
    Ok(summary)
}

fn sanitize(s: &str) -> String {
    let r: String = s.chars().filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
    if r.trim().is_empty() { "未命名".to_string() } else { r.trim().to_string() }
}

fn unique_dst(folder: &Path, fname: &std::ffi::OsStr) -> PathBuf {
    let mut dst = folder.join(fname);
    if !dst.exists() { return dst; }
    let p = Path::new(fname);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("img");
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("jpg");
    let mut k = 2;
    loop {
        dst = folder.join(format!("{}_{}.{}", stem, k, ext));
        if !dst.exists() { return dst; }
        k += 1;
    }
}

fn link_or_copy(src: &Path, dst: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        match std::fs::hard_link(src, dst) {
            Ok(_) => return Ok(()),
            Err(_) => {}
        }
    }
    std::fs::copy(src, dst).map(|_| ())
}
