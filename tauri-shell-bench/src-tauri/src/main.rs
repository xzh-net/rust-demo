//! 应用入口（业务接线层）——竖井实现从本文件生长（spec §7 影响面）。
//! Spike 验证代码已按 spec §6/C-1 清理，实测证据以 spec §6 回填记录为准。
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]
mod commands;

#[cfg(test)]
mod acl_tests;

#[cfg(test)]
mod boundary_probe;

#[cfg(test)]
mod probes;

/// 三件套之③：唯一命令收集点（Task 6，B8 —— tauri-specta rc.30 文档 Setup 章标准形状）。
///
/// `collect_commands!` 一次产出 tauri invoke handler 与 specta 类型收集器：
/// `fn main` 的 `invoke_handler` 接线与探针的 mock invoke 共用本函数，
/// 保证「注册面」只有一份命令清单（三方一致性之③）。
/// 竖井无事件，`mount_events` 按 spec 非目标省略（首个含事件批次再加）。
///
/// `app_info` 是冻结的泛型命令（`AppHandle<R: tauri::Runtime>`，裁决见 Task 4）：
/// `collect_commands!` 的类型收集侧把命令当值传入、无从推断 `R`（E0283），
/// 故按宏自带的泛型路径支持写 `app_info::<R>`（宏对 handler/metadata 侧自动去泛型，
/// 注册面与文档标准形状一致，语义不变）。
fn specta_builder<R: tauri::Runtime>() -> tauri_specta::Builder<R> {
    tauri_specta::Builder::<R>::new().commands(tauri_specta::collect_commands![
        shellbench_shell_core::app_info::<R>,
        commands::demo_ping
    ])
}

fn main() {
    let builder = specta_builder::<tauri::Wry>();

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
