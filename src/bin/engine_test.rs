//! 引擎验证（纯 CLI，无 GUI）：对测试照片跑检测+特征+聚类，打印分组。
//! CI 里用 `cargo run --release --bin engine_test -- <照片目录>` 验证模型效果。
use std::path::Path;
use nsh_app_app::engine;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "ci-test-photos".to_string());
    // 引擎会自动探测 buffalo_s / buffalo_l 下的模型文件
    let candidates = ["assets/models/buffalo_s", "assets/models/buffalo_l"];
    let model_dir = candidates.iter().map(Path::new).find(|p| p.exists()).unwrap_or(Path::new("assets/models/buffalo_s"));
    println!("加载引擎, 模型目录: {}", model_dir.display());

    let engine = match engine::Engine::load(model_dir) {
        Ok(e) => e,
        Err(e) => { eprintln!("引擎加载失败: {e}"); std::process::exit(1); }
    };
    println!("引擎加载成功\n正在分类 {} ...", dir);
    let t0 = std::time::Instant::now();
    let result = match engine::classify(&engine, Path::new(&dir), |_s, _d, _t| {}) {
        Ok(r) => r,
        Err(e) => { eprintln!("分类失败: {e}"); std::process::exit(1); }
    };
    println!("耗时 {:?}", t0.elapsed());
    println!("图片数: {}", result.images.len());
    println!("人脸数: {}", result.items.len());
    println!("分组数: {}", result.groups.len());
    for (i, g) in result.groups.iter().enumerate() {
        let mut names: Vec<String> = g.iter().map(|&idx| {
            result.images[idx].file_name().unwrap().to_string_lossy().to_string()
        }).collect();
        names.sort();
        println!("组{} ({}张): {:?}", i + 1, g.len(), names);
    }
    let noise: Vec<String> = result.noise_images.iter().map(|&idx| {
        result.images[idx].file_name().unwrap().to_string_lossy().to_string()
    }).collect();
    println!("待确认: {:?}", noise);

    // 断言：9张测试照片应分成 2 组（A组5含合影、B组5含合影）
    let groups = result.groups.len();
    let total_files: usize = result.groups.iter().map(|g| g.len()).sum();
    if groups == 2 && total_files == 10 {
        println!("✅ 引擎冒烟测试通过：分2组，共10个（合影进两组）");
    } else {
        eprintln!("❌ 引擎冒烟测试失败：期望2组/10张，实际 {groups}组/{total_files}张");
        std::process::exit(1);
    }
}
