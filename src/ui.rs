//! 应用的样式组件层：基于 nsh_base 的无样式行为组件，加上本应用的观感。
use nsh_base::{ButtonElement, button, theme};
use nsh_core::prelude::*;

/// 主按钮（实心品牌色）
pub fn primary_button(label: impl Into<SharedString>) -> ButtonElement {
    let label = label.into();
    button()
        .px_6()
        .h(px(44.0))
        .rounded(px(10.0))
        .flex_row()
        .items_center()
        .justify_center()
        .bg(move || theme().primary)
        .active(|s| s.opacity(0.82))
        .disabled_style(|s| s.opacity(0.4))
        .child(text(label).text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).text_color(move || theme().primary_foreground))
}

/// 次要按钮（描边）
pub fn ghost_button(label: impl Into<SharedString>) -> ButtonElement {
    let label = label.into();
    button()
        .px_5()
        .h(px(44.0))
        .rounded(px(10.0))
        .flex_row()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .active(|s| s.opacity(0.7))
        .child(text(label).text_size(px(15.0)).text_color(move || theme().foreground))
}

/// 卡片容器
#[allow(dead_code)]
pub fn card() -> View {
    view()
        .bg(move || theme().card)
        .rounded(move || px(theme().number("radius").unwrap_or(12.0)))
        .border_1()
        .border_color(move || theme().border)
        .p_6()
}
