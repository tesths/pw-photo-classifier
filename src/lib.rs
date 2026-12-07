//! 班级照片分类器 · 本地离线桌面客户端
//! 流程：选文件夹/拖入照片 → 自动分类（固定最优参数）→ 应用内预览分组 → 改名 → 导出。

pub mod engine;
mod ui;

use std::path::PathBuf;

use nsh_base::{input, theme};
use nsh_core::element::desktop::window as app_window;
use nsh_core::file_dialog::OpenDialog;
use nsh_core::prelude::*;

use engine::{ClassifyResult, Engine};

#[native_module("app/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// 应用阶段
#[derive(Clone, PartialEq)]
enum Stage {
    /// 首页：选文件夹
    Home,
    /// 分类中
    Running { stage: String, done: usize, total: usize },
    /// 结果预览
    Result,
    /// 出错
    Error(String),
}

/// 一个孩子分组（供界面展示）
#[derive(Clone, PartialEq)]
struct GroupView {
    index: usize,
    name: String,
    count: usize,
    thumbs: Vec<SharedString>,   // 缩略图文件路径
    images: Vec<SharedString>,   // 原图路径
}

/// 应用级状态
#[derive(Clone, Copy)]
struct Store {
    stage: Signal<Stage>,
    groups: Signal<Vec<GroupView>>,
    noise: Signal<Vec<SharedString>>,
    folder: Signal<SharedString>,
    engine_ready: Signal<bool>,
    saved_ok: Signal<bool>,
}

fn make_store() -> Store {
    Store {
        stage: signal(Stage::Home),
        groups: signal(Vec::new()),
        noise: signal(Vec::new()),
        folder: signal(SharedString::from("")),
        engine_ready: signal(false),
        saved_ok: signal(false),
    }
}

#[component]
pub fn App() -> impl IntoElement {
    let store = make_store();
    // 开发/自动化：若设置了 AUTO_DIR，延迟到正确的反应式上下文中自动分类
    if let Ok(dir) = std::env::var("AUTO_DIR") {
        if !dir.is_empty() {
            spawn(async move {
                // 等首帧挂载后再触发，避免在组件体里写信号
                timer(std::time::Duration::from_millis(300)).await;
                store.folder.set(SharedString::from(dir));
                start_classify(store);
            });
        }
    }
    let content = move || {
        view()
            .flex_1()
            .bg(move || theme().background)
            .text_color(move || theme().foreground)
            .child(header())
            .child(
                view().flex_1().child(dynamic(move || {
                    match store.stage.get() {
                        Stage::Home => home_page(store).into_element(),
                        Stage::Running { stage, done, total } => running_page(stage, done, total).into_element(),
                        Stage::Result => result_page(store).into_element(),
                        Stage::Error(e) => error_page(store, e).into_element(),
                    }
                })),
            )
    };
    app_window().id("main").content(content)
}

/// 顶部标题栏
fn header() -> impl IntoElement {
    view()
        .h(px(56.0))
        .flex_row()
        .items_center()
        .justify_between()
        .px_6()
        .border_b_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .child(
            view().flex_row().items_center().gap_3()
                .child(text("📷").text_size(px(20.0)))
                .child(text("班级照片分类器").text_size(px(16.0)).font_weight(FontWeight::SEMIBOLD)),
        )
        .child(
            view().px_3().py_1().rounded(px(999.0)).bg(move || theme().accent)
                .child(text("🔒 本地离线 · 不联网").text_size(px(12.0)).text_color(move || theme().accent_foreground)),
        )
}

// ============ 首页 ============
fn home_page(store: Store) -> impl IntoElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .p_8()
        .child(
            view()
                .w(px(560.0))
                .flex_col()
                .items_center()
                .gap_6()
                .child(text("把照片拖进来，或选一个文件夹").text_size(px(22.0)).font_weight(FontWeight::SEMIBOLD))
                .child(text("自动把每个孩子的照片分到一个文件夹，合影会自动放进每个孩子的文件夹").text_size(px(14.0)).text_color(move || theme().muted_foreground))
                // 拖拽区
                .child(
                    view()
                        .w_full()
                        .h(px(220.0))
                        .rounded(px(16.0))
                        .border_2()
                        .border_color(move || theme().border)
                        .bg(move || theme().card)
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .on_file_drop(move |e: &nsh_core::element::FileDropEvent| {
                            let uris = &e.uris;
                            let paths: Vec<PathBuf> = uris.iter().filter_map(|u| file_uri_to_path(u)).collect();
                            if let Some(first) = paths.first() {
                                // 若拖入的是文件夹，用文件夹；若拖入的是文件，用其父目录
                                let dir = if first.is_dir() { first.clone() } else { first.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| first.clone()) };
                                store.folder.set(SharedString::from(dir.to_string_lossy().to_string()));
                                start_classify(store);
                            }
                        })
                        .child(text("📁").text_size(px(52.0)))
                        .child(text("拖拽照片文件夹到这里").text_size(px(15.0)).text_color(move || theme().muted_foreground))
                        .child(text("或者").text_size(px(12.0)).text_color(move || theme().muted_foreground))
                        .child(
                            ui::primary_button("选择照片文件夹")
                                .on_press(move || pick_folder(store)),
                        ),
                )
                .child(text("支持 jpg / png / webp / heic 等常见照片格式").text_size(px(12.0)).text_color(move || theme().muted_foreground)),
        )
}

fn pick_folder(store: Store) {
    let picked = pick_paths(OpenDialog::folders().button_label("选择"));
    spawn(async move {
        match picked.await {
            Ok(Some(paths)) => {
                if let Some(p) = paths.first() {
                    store.folder.set(SharedString::from(p.to_string_lossy().to_string()));
                    start_classify(store);
                }
            }
            Ok(None) => {}
            Err(e) => log::warn!("文件对话框失败: {e}"),
        }
    });
}

// ============ 处理中 ============
fn running_page(stage: String, done: usize, total: usize) -> impl IntoElement {
    let pct = if total > 0 { (done as f32 / total as f32 * 100.0).min(100.0) } else { 0.0 };
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .p_8()
        .child(
            view()
                .w(px(480.0))
                .flex_col()
                .items_center()
                .gap_5()
                .child(text("⏳").text_size(px(48.0)))
                .child(text(stage).text_size(px(18.0)).font_weight(FontWeight::SEMIBOLD))
                .child(
                    view().w_full().h(px(10.0)).rounded(px(999.0)).bg(move || theme().muted)
                        .child(view().h_full().rounded(px(999.0)).bg(move || theme().primary).w(px(pct / 100.0 * 480.0))),
                )
                .child(text(format!("{done} / {total}")).text_size(px(13.0)).text_color(move || theme().muted_foreground))
                .child(text("第一次运行需要加载人脸模型，会稍慢，请稍候…").text_size(px(12.0)).text_color(move || theme().muted_foreground)),
        )
}

// ============ 结果预览 ============
fn result_page(store: Store) -> impl IntoElement {
    let groups = store.groups.get();
    let n = groups.len();
    view()
        .flex_1()
        .flex_col()
        .child(
            // 顶部操作条
            view()
                .h(px(64.0)).flex_row().items_center().justify_between().px_6()
                .border_b_1().border_color(move || theme().border).bg(move || theme().card)
                .child(
                    view().flex_col()
                        .child(text(format!("已分成 {n} 组")).text_size(px(16.0)).font_weight(FontWeight::SEMIBOLD))
                        .child(text("看看分得对不对，可以给每组改成孩子的名字").text_size(px(12.0)).text_color(move || theme().muted_foreground)),
                )
                .child(
                    view().flex_row().items_center().gap_3()
                        .child(ui::ghost_button("重新选择").on_press(move || { store.stage.set(Stage::Home); }))
                        .child(ui::primary_button("导出到文件夹").on_press(move || export_result(store))),
                ),
        )
        .child(
            // 分组列表（可滚动）
            scroll()
                .flex_1()
                .child(
                    view().p_5().flex_col().gap_4()
                        .children(groups.iter().map(|g| group_card(store, g.clone())))
                        .child(if store.noise.get().is_empty() { view().h(px(0.0)).into_element() } else { noise_card(store).into_element() }),
                ),
        )
}

fn group_card(store: Store, g: GroupView) -> impl IntoElement {
    let name_sig = signal(g.name.clone());
    let cid = g.index;
    let thumbs = g.thumbs.clone();
    view()
        .bg(move || theme().card)
        .rounded(move || px(theme().number("radius").unwrap_or(12.0)))
        .border_1().border_color(move || theme().border)
        .p_4().flex_col().gap_3()
        .child(
            view().flex_row().items_center().gap_3()
                .child(
                    input()
                        .value(move || name_sig.get())
                        .on_change(move |t: &str| {
                            name_sig.set(t.to_string());
                            store.groups.update(|gs| { if let Some(g) = gs.iter_mut().find(|x| x.index == cid) { g.name = t.to_string(); } });
                        })
                        .flex_1().h(px(40.0)).px(px(12.0)).rounded(px(8.0)).border_1()
                        .border_color(move || theme().border).bg(move || theme().card),
                )
                .child(
                    view().px_3().py_1().rounded(px(999.0)).bg(move || theme().accent)
                        .child(text(format!("{} 张照片", g.count)).text_size(px(12.0)).text_color(move || theme().accent_foreground)),
                ),
        )
        .child(
            // 缩略图墙
            view().flex_row().flex_wrap().gap_3()
                .children(thumbs.iter().map(|t| {
                    let src = t.clone();
                    let open_src = t.to_string();
                    view().w(px(108.0)).h(px(92.0)).rounded(px(8.0)).overflow_hidden().bg(move || theme().muted)
                        .active(|s| s.opacity(0.7))
                        .on_press(move || { let _ = open_path(PathBuf::from(&open_src)); })
                        .child(image(src.clone()).object_fit(ResizeMode::Cover).w(px(108.0)).h(px(92.0)))
                })),
        )
}

fn noise_card(store: Store) -> impl IntoElement {
    let noise = store.noise.get();
    view()
        .bg(move || theme().card)
        .rounded(move || px(theme().number("radius").unwrap_or(12.0)))
        .border_1().border_color(move || theme().border)
        .p_4().flex_col().gap_3()
        .child(
            view().flex_col()
                .child(text("待确认").text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD))
                .child(text("这些照片里没认出清晰的人脸，或只出现一次，请人工看看").text_size(px(12.0)).text_color(move || theme().muted_foreground)),
        )
        .child(
            view().flex_row().flex_wrap().gap_3()
                .children(noise.iter().map(|t| {
                    let src = t.clone();
                    view().w(px(72.0)).h(px(64.0)).rounded(px(6.0)).overflow_hidden().bg(move || theme().muted)
                        .child(image(src.clone()).object_fit(ResizeMode::Cover).w(px(84.0)).h(px(72.0)))
                })),
        )
}

// ============ 出错 ============
fn error_page(store: Store, msg: String) -> impl IntoElement {
    view()
        .flex_1().items_center().justify_center().p_8()
        .child(
            view().w(px(480.0)).flex_col().items_center().gap_4()
                .child(text("😕").text_size(px(44.0)))
                .child(text(msg).text_size(px(15.0)).text_color(move || theme().foreground))
                .child(ui::primary_button("重新选择").on_press(move || { store.stage.set(Stage::Home); })),
        )
}

// ============ 业务逻辑 ============

/// 全局保存分类结果（供导出用）
static RESULT: Mutex<Option<ClassifyResult>> = Mutex::new(None);
use std::sync::Mutex;

fn start_classify(store: Store) {
    let dir = store.folder.get().to_string();
    store.stage.set(Stage::Running { stage: "正在加载人脸模型".into(), done: 0, total: 0 });

    // 模型目录：优先可执行文件旁的 assets
    let model_dir = model_dir();
    let store_copy = store;

    spawn(async move {
        // 在后台线程加载引擎+分类，避免卡界面
        let task = background(async move {
            diag_log(&format!("开始加载模型, model_dir={:?}", model_dir));
            // catch_unwind 兜底：即便底层 panic（如 ONNX 运行时问题），也转成错误显示，而非静默卡住
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let engine = Engine::load(&model_dir)?;
                diag_log("模型加载成功");
                let res = engine::classify(&engine, std::path::Path::new(&dir), |stage, d, t| {
                    let _ = (stage, d, t);
                });
                res
            }));
            match outcome {
                Ok(r) => {
                    if let Err(e) = &r { diag_log(&format!("分类失败: {e}")); } else { diag_log("分类完成"); }
                    r
                }
                Err(p) => {
                    let msg = panic_msg(p);
                    diag_log(&format!("PANIC: {msg}"));
                    Err(format!("程序内部错误：{msg}"))
                }
            }
        }).await;

        // 简化的进度：先在前面显示"加载中"，结果回来再切结果
        match task {
            Ok(Ok(result)) => {
                let groups = build_group_views(&result);
                let noise = result.noise_images.iter().map(|&i| SharedString::from(result.images[i].to_string_lossy().to_string())).collect::<Vec<_>>();
                *RESULT.lock().unwrap() = Some(result);
                store_copy.groups.set(groups);
                store_copy.noise.set(noise);
                store_copy.stage.set(Stage::Result);
                // 自动化/批处理：若设置 AUTO_EXPORT，自动导出到该目录
                if let Ok(out) = std::env::var("AUTO_EXPORT") {
                    if !out.is_empty() {
                        let names: Vec<String> = store_copy.groups.with(|gs| gs.iter().map(|g| g.name.clone()).collect());
                        if let Some(result) = RESULT.lock().unwrap().as_ref() {
                            let _ = engine::export(result, std::path::Path::new(&out), &names);
                        }
                    }
                }
            }
            Ok(Err(e)) => store_copy.stage.set(Stage::Error(e)),
            Err(e) => store_copy.stage.set(Stage::Error(format!("后台任务出错：{e}"))),
        }
    });
}

fn build_group_views(result: &ClassifyResult) -> Vec<GroupView> {
    result.groups.iter().enumerate().map(|(i, g)| {
        let images: Vec<SharedString> = g.iter().map(|&idx| SharedString::from(result.images[idx].to_string_lossy().to_string())).collect();
        GroupView {
            index: i,
            name: format!("孩子{}", i + 1),
            count: g.len(),
            thumbs: images.clone(),
            images,
        }
    }).collect()
}

fn export_result(store: Store) {
    let groups = store.groups.get();
    let folder = store.folder.get().to_string();
    let out_dir = default_export_dir(&folder);
    let result_guard = RESULT.lock().unwrap();
    if let Some(result) = result_guard.as_ref() {
        let names: Vec<String> = groups.iter().map(|g| g.name.clone()).collect();
        match engine::export(result, std::path::Path::new(&out_dir), &names) {
            Ok(summary) => {
                store.saved_ok.set(true);
                log::info!("导出成功: {:?} -> {}", summary, out_dir);
                let _ = reveal_path(PathBuf::from(&out_dir));
                store.stage.set(Stage::Home);
            }
            Err(e) => store.stage.set(Stage::Error(format!("导出失败：{e}"))),
        }
    }
}

fn default_export_dir(folder: &str) -> String {
    let p = PathBuf::from(folder);
    let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "照片".into());
    let parent = p.parent().map(|s| s.to_path_buf()).unwrap_or_else(|| p.clone());
    parent.join(format!("{}_分类结果", name)).to_string_lossy().to_string()
}

/// 把诊断信息追加写入日志文件（dataDir/photo-sorter.log），供 Windows 排查用
fn panic_msg(p: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = p.downcast_ref::<&str>() { s.to_string() }
    else if let Some(s) = p.downcast_ref::<String>() { s.clone() }
    else { "未知错误".to_string() }
}

fn diag_log(msg: &str) {
    let line = format!("[{}] {}\n", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0), msg);
    let _ = std::fs::OpenOptions::new().create(true).append(true)
        .open(log_path()).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
}

fn log_path() -> PathBuf {
    if let Some(d) = data_dir() {
        let _ = std::fs::create_dir_all(&d);
        d.join("photo-sorter.log")
    } else {
        std::env::temp_dir().join("photo-sorter.log")
    }
}

fn model_dir() -> PathBuf {
    // 打包后在可执行文件旁找 assets/models/buffalo_l；开发时用项目 assets
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("assets/models/buffalo_l");
            if p.exists() { return p; }
            // macOS .app: Contents/MacOS/ -> Contents/Resources
            let p2 = dir.parent().map(|d| d.join("Resources/assets/models/buffalo_l"));
            if let Some(p) = p2 { if p.exists() { return p; } }
        }
    }
    PathBuf::from("assets/models/buffalo_l")
}

fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let s = uri.strip_prefix("file://").unwrap_or(uri);
    // 处理 percent 编码（简单情况）
    let decoded = percent_decode(s);
    Some(PathBuf::from(decoded))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
