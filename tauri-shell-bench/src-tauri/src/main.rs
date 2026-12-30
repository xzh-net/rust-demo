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

use shellbench_shell_core::{
    display_areas, load_state, restore_state, restore_then_reveal, track_window_state, RevealHub,
    RevealPath, REVEAL_TIMEOUT_MS,
};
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
            // 揭示枢纽（三路汇聚点）与路②超时兜底在下方 restore_then_reveal 的 reveal 步挂载。
            let window = app
                .get_webview_window("main")
                .expect("conf windows[0] 缺 label=main 窗口（B1/T2 静态断言同源）");

            // 窗口状态（模块 3 T3，spec D3/D5/D6）：状态文件在应用配置目录；
            // 显示器工作区换算到逻辑空间供防跨屏判定（fit_to_displays 输入）。
            let state_path = app
                .path()
                .app_config_dir()
                .expect("app_config_dir 不可解析（窗口状态文件定位失败）")
                .join("window-state.json");
            let displays = display_areas(&window);
            let app_handle = app.handle().clone();

            // 接线顺序（Focus 1 / spec D6）：load → apply（Logical 位置/尺寸 +
            // maximized 则 maximize）→ **然后才**进入揭示三路——恢复在隐藏期完成，
            // 用户永不见窗口跳变；现有 RevealState 三路接线不动。
            let restored = restore_then_reveal(
                || load_state(&state_path, &displays),
                |state| restore_state(&window, state),
                || {
                    let hub = RevealHub::new(window.clone());
                    app_handle.manage(hub.clone());
                    // 路②：REVEAL_TIMEOUT_MS 超时兜底——首路之外 no-op（幂等，spec D2）
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(REVEAL_TIMEOUT_MS));
                        hub.trigger(RevealPath::Timeout);
                    });
                },
            );

            // 事件跟踪（spec D6）：Resized/Moved → 400ms 防抖；maximize 相对变化与
            // CloseRequested → 立即写（close 先写后任何 prevent_close，为模块 6 留
            // 正确性）；is_minimized() 守卫全程生效。句柄析构不停止跟踪（订阅与
            // 到期唤醒独立存活），显式 stop() 才停（测试/后续模块用）。
            let _tracker = track_window_state(window.clone(), &restored, &state_path);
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
