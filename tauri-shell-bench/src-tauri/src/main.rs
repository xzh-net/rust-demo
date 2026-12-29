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

use shellbench_shell_core::{RevealHub, RevealPath, REVEAL_TIMEOUT_MS};
use tauri::Manager;

/// 三件套之③：唯一命令收集点（Task 6，B8 —— tauri-specta rc.30 文档 Setup 章标准形状）。
///
/// `collect_commands!` 一次产出 tauri invoke handler 与 specta 类型收集器：
/// `fn main` 的 `invoke_handler` 接线与探针的 mock invoke 共用本函数，
/// 保证「注册面」只有一份命令清单（三方一致性之③）。
/// 竖井无事件，`mount_events` 按 spec 非目标省略（首个含事件批次再加）。
///
/// `app_info`/`window_ready`/窗口域五件是冻结的泛型命令（`AppHandle<R: tauri::Runtime>` /
/// `Window<R: tauri::Runtime>`，裁决见 Task 4/5）：`collect_commands!` 的类型收集侧把命令当值
/// 传入、无从推断 `R`（E0283），故按宏自带的泛型路径支持写 `::<R>`（宏对 handler/metadata 侧
/// 自动去泛型，注册面与文档标准形状一致，语义不变）。
fn specta_builder<R: tauri::Runtime>() -> tauri_specta::Builder<R> {
    tauri_specta::Builder::<R>::new().commands(tauri_specta::collect_commands![
        shellbench_shell_core::app_info::<R>,
        shellbench_shell_core::window_ready::<R>,
        shellbench_shell_core::window_minimize::<R>,
        shellbench_shell_core::window_maximize::<R>,
        shellbench_shell_core::window_close::<R>,
        shellbench_shell_core::window_is_maximized::<R>,
        shellbench_shell_core::window_start_dragging::<R>,
        commands::demo_ping
    ])
}

fn main() {
    let builder = specta_builder::<tauri::Wry>();

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(|app| {
            // 揭示接线（spec D2，模块 2 Task 3）：窗口以 visible:false 起步（Task 2 conf），
            // 此处挂揭示枢纽（三路汇聚点）并起路②超时兜底。
            let window = app
                .get_webview_window("main")
                .expect("conf windows[0] 缺 label=main 窗口（B1/T2 静态断言同源）");
            let hub = RevealHub::new(window);
            app.manage(hub.clone());
            // 路②：REVEAL_TIMEOUT_MS 超时兜底——首路之外 no-op（幂等，spec D2）
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(REVEAL_TIMEOUT_MS));
                hub.trigger(RevealPath::Timeout);
            });
            Ok(())
        })
        .on_page_load(|webview, payload| {
            // 路③：加载完成或失败——成败都触发（spec D2）。2.13 实测形态：
            // PageLoadEvent 仅 Started/Finished、无失败变体，Windows WebView2 的
            // NavigationCompleted 成败同落 Finished（wry 未读 IsSuccess），
            // 故失败场景同样到达本路（另由路②超时兜底）——载荷标签不参与汇聚判定。
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                if let Some(hub) = webview.try_state::<RevealHub<tauri::Wry>>() {
                    hub.trigger(RevealPath::Load(Ok(())));
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
