//! 纯 Rust 人脸引擎：SCRFD 检测 + ArcFace 特征 + DBSCAN 聚类。
//! 模型为 InsightFace buffalo_l 的 ONNX（det_10g.onnx 检测、w600k_r50.onnx 识别）。
//! 与 Python insightface 的行为对齐：BGR、SCRFD 锚框解码、5点对齐到 112x112、特征 L2 归一化。

use std::path::Path;
use std::sync::Mutex;

use image::DynamicImage;
use ndarray::Array;
use ort::session::Session;
use ort::value::Tensor;

/// 检测框
#[derive(Clone, Debug)]
pub struct Face {
    pub bbox: [f32; 4],      // x1,y1,x2,y2 (原图坐标)
    pub kps: [[f32; 2]; 5],  // 5 关键点 (原图坐标)
    pub score: f32,
}

const DET_SIZE: usize = 640;
const STRIDES: [usize; 3] = [8, 16, 32];
const NUM_ANCHORS: usize = 2;

/// 引擎：持有 ONNX 会话。会话非线程安全，用 Mutex 包起来以便并行调用时串行访问。
pub struct Engine {
    det: Mutex<Session>,
    rec: Mutex<Session>,
}

impl Engine {
    pub fn load(model_dir: &Path) -> Result<Self, String> {
        let env = ort::init().with_name("face-engine").with_telemetry(false).build().map_err(|e| e.to_string())?;
        // 自动探测：优先小模型 buffalo_s（约 26MB），其次大模型 buffalo_l（约 190MB）
        let det_path = ["det_500m.onnx", "det_10g.onnx"].iter()
            .map(|n| model_dir.join(n)).find(|p| p.exists())
            .ok_or_else(|| format!("缺少检测模型（det_500m.onnx 或 det_10g.onnx），目录: {}", model_dir.display()))?;
        let rec_path = ["w600k_mbf.onnx", "w600k_r50.onnx"].iter()
            .map(|n| model_dir.join(n)).find(|p| p.exists())
            .ok_or_else(|| format!("缺少识别模型（w600k_mbf.onnx 或 w600k_r50.onnx），目录: {}", model_dir.display()))?;
        let det = Session::builder(&env)
            .map_err(|e| e.to_string())?
            .with_intra_threads(4)
            .map_err(|e| e.to_string())?
            .commit_from_file(&det_path)
            .map_err(|e| e.to_string())?;
        let rec = Session::builder(&env)
            .map_err(|e| e.to_string())?
            .with_intra_threads(4)
            .map_err(|e| e.to_string())?
            .commit_from_file(&rec_path)
            .map_err(|e| e.to_string())?;
        Ok(Self { det: Mutex::new(det), rec: Mutex::new(rec) })
    }

    /// 检测图中所有人脸
    pub fn detect(&self, img: &DynamicImage) -> Result<Vec<Face>, String> {
        let (orig_w, orig_h) = (img.width() as f32, img.height() as f32);
        // 等比缩放到 DET_SIZE
        let (rw, rh) = {
            let s = (DET_SIZE as f32 / orig_w).min(DET_SIZE as f32 / orig_h);
            ((orig_w * s) as u32, (orig_h * s) as u32)
        };
        let resized = img.resize_exact(rw, rh, image::imageops::FilterType::Triangle).to_rgb8();
        let scale = (orig_w / rw as f32, orig_h / rh as f32);

        // 构建 BGR 1x3x640x640, 用 insightface 的归一化 (x-127.5)/128
        let mut data = vec![0f32; 3 * DET_SIZE * DET_SIZE];
        for (x, y, px) in resized.enumerate_pixels() {
            let b = px[2] as f32; let g = px[1] as f32; let r = px[0] as f32;
            let vi = (y as usize) * DET_SIZE + (x as usize);
            // pad 区域保持 0
            data[0 * DET_SIZE * DET_SIZE + vi] = (b - 127.5) / 128.0;
            data[1 * DET_SIZE * DET_SIZE + vi] = (g - 127.5) / 128.0;
            data[2 * DET_SIZE * DET_SIZE + vi] = (r - 127.5) / 128.0;
        }
        let input = Tensor::from_array(([1usize, 3, DET_SIZE, DET_SIZE], data)).map_err(|e| e.to_string())?;

        let mut det = self.det.lock().map_err(|e| e.to_string())?;
        let input_name = det.inputs()[0].name().to_string();
        let outputs = det.run(ort::inputs![input_name => input]).map_err(|e| e.to_string())?;

        // SCRFD 输出：每个尺度 [score(n,1), bbox(n,4), kps(n,10)]
        // 输出名顺序按模型实际：这里按 shape 的第一维区分 stride
        let mut scores: Vec<(usize, Vec<f32>)> = Vec::new(); // (stride_idx, data)
        let mut bboxes: Vec<(usize, Vec<f32>)> = Vec::new();
        let mut kpss: Vec<(usize, Vec<f32>)> = Vec::new();

        for (_name, val) in outputs.iter() {
            let (shape, d) = val.try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
            let n = shape[0] as usize;
            let cols = shape[1] as usize;
            // 通过 n 判断 stride: 640/8=80 -> 80*80*2=12800 (stride8); 40*40*2=3200 (stride16); 20*20*2=800 (stride32)
            let si = match n {
                12800 => 0,
                3200 => 1,
                800 => 2,
                _ => continue,
            };
            let v = d.to_vec();
            match cols {
                1 => scores.push((si, v)),
                4 => bboxes.push((si, v)),
                10 => kpss.push((si, v)),
                _ => {}
            }
        }

        let nms_thresh = 0.4f32;
        let conf_thresh = 0.5f32;
        let mut results: Vec<Face> = Vec::new();

        for si in 0..3 {
            let stride = STRIDES[si] as f32;
            let fm = (DET_SIZE as f32 / stride) as usize; // 80/40/20
            let score = match scores.iter().find(|(s, _)| *s == si) { Some((_, d)) => d, None => continue };
            let bbox = match bboxes.iter().find(|(s, _)| *s == si) { Some((_, d)) => d, None => continue };
            let kps = match kpss.iter().find(|(s, _)| *s == si) { Some((_, d)) => d, None => continue };

            for i in 0..(fm * fm * NUM_ANCHORS) {
                let sc = score[i];
                if sc < conf_thresh { continue; }
                // anchor 中心：i 对应的 (row, col, anchor)
                let pos = i / NUM_ANCHORS;
                let row = (pos / fm) as f32;
                let col = (pos % fm) as f32;
                let cx = col * stride;
                let cy = row * stride;
                let b = &bbox[i * 4..i * 4 + 4];
                let x1 = cx - b[0] * stride;
                let y1 = cy - b[1] * stride;
                let x2 = cx + b[2] * stride;
                let y2 = cy + b[3] * stride;
                let k = &kps[i * 10..i * 10 + 10];
                let mut pts = [[0f32; 2]; 5];
                for j in 0..5 {
                    pts[j] = [cx + k[j * 2] * stride, cy + k[j * 2 + 1] * stride];
                }
                // 映射回原图
                let bbox_o = [x1 * scale.0, y1 * scale.1, x2 * scale.0, y2 * scale.1];
                let mut pts_o = [[0f32; 2]; 5];
                for j in 0..5 { pts_o[j] = [pts[j][0] * scale.0, pts[j][1] * scale.1]; }
                results.push(Face { bbox: bbox_o, kps: pts_o, score: sc });
            }
        }

        // NMS
        let kept = nms(&results, nms_thresh);
        Ok(kept)
    }

    /// 提取单张脸的 512 维特征（已 L2 归一化）
    pub fn embed(&self, img: &DynamicImage, face: &Face) -> Result<Vec<f32>, String> {
        let aligned = align_face(img, &face.kps)?; // 112x112 RGB
        let mut data = vec![0f32; 3 * 112 * 112];
        for (x, y, px) in aligned.enumerate_pixels() {
            let vi = (y as usize) * 112 + (x as usize);
            // ArcFace 标准：(rgb - 127.5)/127.5, RGB 顺序
            data[0 * 112 * 112 + vi] = (px[0] as f32 - 127.5) / 127.5;
            data[1 * 112 * 112 + vi] = (px[1] as f32 - 127.5) / 127.5;
            data[2 * 112 * 112 + vi] = (px[2] as f32 - 127.5) / 127.5;
        }
        let input = Tensor::from_array(([1usize, 3, 112, 112], data)).map_err(|e| e.to_string())?;
        let mut rec = self.rec.lock().map_err(|e| e.to_string())?;
        let input_name = rec.inputs()[0].name().to_string();
        let outputs = rec.run(ort::inputs![input_name => input]).map_err(|e| e.to_string())?;
        let (_name, val) = outputs.iter().next().ok_or("识别无输出")?;
        let (_shape, d) = val.try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
        let mut v = d.to_vec();
        let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 { for x in v.iter_mut() { *x /= norm; } }
        Ok(v)
    }
}

/// 5 点仿射对齐到 112x112（ArcFace 标准目标点）
fn align_face(img: &DynamicImage, kps: &[[f32; 2]; 5]) -> Result<image::RgbImage, String> {
    // ArcFace 112x112 标准参考点
    const DST: [[f32; 2]; 5] = [
        [38.2946, 51.6963],
        [73.5318, 51.5014],
        [56.0252, 71.7366],
        [41.5493, 92.3655],
        [70.7299, 92.2041],
    ];
    // 采样时用目标坐标(dst)反查原图坐标(src)，所以求 dst -> src 的仿射
    let m = estimate_affine(&DST, kps)?; // 2x3, 输入目标点, 输出原图点
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    let mut out = image::RgbImage::new(112, 112);
    for y in 0..112u32 {
        for x in 0..112u32 {
            let sx = m[0] * x as f32 + m[1] * y as f32 + m[2];
            let sy = m[3] * x as f32 + m[4] * y as f32 + m[5];
            if sx >= 0.0 && sy >= 0.0 && sx < w as f32 && sy < h as f32 {
                let px = rgb.get_pixel(sx as u32, sy as u32);
                out.put_pixel(x, y, *px);
            }
        }
    }
    Ok(out)
}

/// 用最小二乘求 2x3 仿射变换（src 5点 -> dst 5点）
fn estimate_affine(src: &[[f32; 2]; 5], dst: &[[f32; 2]; 5]) -> Result<[f32; 6], String> {
    // 解 Ax=b，两组方程（x 和 y），未知数 [a,b,c] 和 [d,e,f]
    // 设计矩阵每行 [sx, sy, 1]
    let mut a = Array::zeros((5, 3));
    for i in 0..5 { a[[i, 0]] = src[i][0]; a[[i, 1]] = src[i][1]; a[[i, 2]] = 1.0; }
    let at = a.t();
    let ata = at.dot(&a);
    let ata_inv = inv3(&ata).ok_or("仿射矩阵不可逆")?;
    let mut coeffs = [0f32; 6];
    for (ci, col) in [0usize, 1usize].iter().enumerate() {
        let mut b = Array::zeros(5);
        for i in 0..5 { b[i] = dst[i][*col]; }
        let atb = at.dot(&b);
        let x = ata_inv.dot(&atb);
        // x = [a,b,c] 或 [d,e,f]
        let base = ci * 3;
        coeffs[base] = x[0]; coeffs[base + 1] = x[1]; coeffs[base + 2] = x[2];
    }
    Ok(coeffs)
}

/// 3x3 矩阵求逆
fn inv3(m: &ndarray::Array2<f32>) -> Option<ndarray::Array2<f32>> {
    let a = m[[0, 0]]; let b = m[[0, 1]]; let c = m[[0, 2]];
    let d = m[[1, 0]]; let e = m[[1, 1]]; let f = m[[1, 2]];
    let g = m[[2, 0]]; let h = m[[2, 1]]; let i = m[[2, 2]];
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if det.abs() < 1e-10 { return None; }
    let id = 1.0 / det;
    let mut r = ndarray::Array2::zeros((3, 3));
    r[[0, 0]] = (e * i - f * h) * id; r[[0, 1]] = (c * h - b * i) * id; r[[0, 2]] = (b * f - c * e) * id;
    r[[1, 0]] = (f * g - d * i) * id; r[[1, 1]] = (a * i - c * g) * id; r[[1, 2]] = (c * d - a * f) * id;
    r[[2, 0]] = (d * h - e * g) * id; r[[2, 1]] = (b * g - a * h) * id; r[[2, 2]] = (a * e - b * d) * id;
    Some(r)
}

/// 非极大值抑制
fn nms(faces: &[Face], thresh: f32) -> Vec<Face> {
    let mut v: Vec<Face> = faces.to_vec();
    v.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep: Vec<Face> = Vec::new();
    for f in v {
        let mut ok = true;
        for k in &keep {
            if iou(&f.bbox, &k.bbox) > thresh { ok = false; break; }
        }
        if ok { keep.push(f); }
    }
    keep
}

fn iou(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let x1 = a[0].max(b[0]); let y1 = a[1].max(b[1]);
    let x2 = a[2].min(b[2]); let y2 = a[3].min(b[3]);
    let w = (x2 - x1).max(0.0); let h = (y2 - y1).max(0.0);
    let inter = w * h;
    let aa = (a[2] - a[0]).max(0.0) * (a[3] - a[1]).max(0.0);
    let bb = (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0);
    if aa + bb - inter <= 0.0 { 0.0 } else { inter / (aa + bb - inter) }
}
