//! 引擎验证：对测试照片跑检测+特征+聚类，打印分组，与 Python 基准对拍。
use std::path::Path;
use nsh_app_app::engine;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/engine_test_photos".to_string());
    let model_dir = Path::new("assets/models/buffalo_l");
    println!("加载引擎...");
    let engine = match engine::Engine::load(model_dir) {
        Ok(e) => e,
        Err(e) => { eprintln!("引擎加载失败: {e}"); std::process::exit(1); }
    };
    println!("引擎加载成功\n正在分类 {} ...", dir);
    let t0 = std::time::Instant::now();
    let result = match engine::classify(&engine, Path::new(&dir), |stage, d, t| {
        if t > 0 { eprintln!("  [{stage}] {d}/{t}"); }
    }) {
        Ok(r) => r,
        Err(e) => { eprintln!("分类失败: {e}"); std::process::exit(1); }
    };
    println!("\n耗时 {:?}", t0.elapsed());
    println!("图片数: {}", result.images.len());
    println!("人脸数: {}", result.items.len());
    println!("分组数: {}", result.groups.len());
    for (i, g) in result.groups.iter().enumerate() {
        let names: Vec<String> = g.iter().map(|&idx| {
            result.images[idx].file_name().unwrap().to_string_lossy().to_string()
        }).collect();
        let mut s = names.clone(); s.sort();
        println!("组{} ({}张): {:?}", i + 1, g.len(), s);
    }
    let noise: Vec<String> = result.noise_images.iter().map(|&idx| {
        result.images[idx].file_name().unwrap().to_string_lossy().to_string()
    }).collect();
    println!("待确认: {:?}", noise);
}
