//! `window_*` 壳命令五件（spec D4，模块 2 Task 5）：窗口域命令归壳层。
//!
//! 命令形态沿 `app_info`/`window_ready` 先例：`#[tauri::command]` 泛型 +
//! 统一入口 `crate::invoke::invoke("window", "<action>", ...)`（A2 全限定形态）。
//! 五命令 = `window_minimize` / `window_maximize`（toggle，回执 `MaximizedState`）/
//! `window_close` / `window_is_maximized`（回执 `MaximizedState`）/
//! `window_start_dragging`；minimize/close/start_dragging 回执 `WindowOk`。
//! 错误映射：`tauri::Error` → `ShellError`（`contract/error.rs` 的 blanket
//! `From<E: std::error::Error>` → `BackendCode::Internal`，message 经 scrub、
//! cause 仅内部留证）。

use shellbench_contract::{FrontendError, MaximizedState, WindowOk};

/// 最小化窗口（spec D4）：回执 `WindowOk`。
#[tauri::command]
pub fn window_minimize<R: tauri::Runtime>(
    window: tauri::Window<R>,
) -> Result<WindowOk, FrontendError> {
    crate::invoke::invoke("window", "minimize", || {
        window.minimize()?;
        Ok(WindowOk { ok: true })
    })
}

/// 最大化切换（spec D4 toggle）：读当前最大化态并取反执行——未最大化则 `maximize`、
/// 已最大化则 `unmaximize`——回执切换后的 `MaximizedState`。
#[tauri::command]
pub fn window_maximize<R: tauri::Runtime>(
    window: tauri::Window<R>,
) -> Result<MaximizedState, FrontendError> {
    crate::invoke::invoke("window", "maximize", || {
        let was_maximized = window.is_maximized()?;
        if was_maximized {
            window.unmaximize()?;
        } else {
            window.maximize()?;
        }
        // 回执切换后的目标状态（操作成功即达成；刻意不回读 `is_maximized`——
        // 回读在平台状态回写延迟时会把刚完成的切换误报成未切换）
        Ok(MaximizedState {
            maximized: !was_maximized,
        })
    })
}

/// 关闭窗口（spec D4）：回执 `WindowOk`。
#[tauri::command]
pub fn window_close<R: tauri::Runtime>(
    window: tauri::Window<R>,
) -> Result<WindowOk, FrontendError> {
    crate::invoke::invoke("window", "close", || {
        window.close()?;
        Ok(WindowOk { ok: true })
    })
}

/// 查询最大化状态（spec D4）：回执 `MaximizedState`。
#[tauri::command]
pub fn window_is_maximized<R: tauri::Runtime>(
    window: tauri::Window<R>,
) -> Result<MaximizedState, FrontendError> {
    crate::invoke::invoke("window", "is_maximized", || {
        Ok(MaximizedState {
            maximized: window.is_maximized()?,
        })
    })
}

/// 启动窗口拖拽（spec D4 / D5：标题栏拖拽区走本命令，非 `data-tauri-drag-region`）：
/// 回执 `WindowOk`。
#[tauri::command]
pub fn window_start_dragging<R: tauri::Runtime>(
    window: tauri::Window<R>,
) -> Result<WindowOk, FrontendError> {
    crate::invoke::invoke("window", "start_dragging", || {
        window.start_dragging()?;
        Ok(WindowOk { ok: true })
    })
}

#[cfg(test)]
mod window_tests {
    use super::*;
    use tauri::test::{mock_builder, mock_context, noop_assets};

    /// mock 窗口（`tauri::test::MockRuntime`，noop 上下文）：命令直调不经 ACL 管线
    /// （沿 `app_info` 测试配方）。返回持有窗口的 app 与命令参数形态的 `Window<R>`。
    fn mock_window() -> (
        tauri::App<tauri::test::MockRuntime>,
        tauri::Window<tauri::test::MockRuntime>,
    ) {
        let app = mock_builder()
            .build(mock_context(noop_assets()))
            .expect("mock app 构建成功");
        let webview_window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock 窗口构建成功");
        // WebviewWindow → 承载窗口（`AsRef<Webview<R>>` 唯一实现，`Webview::window()` 取句柄）
        let window = webview_window.as_ref().window();
        (app, window)
    }

    #[test]
    fn maximize_toggles_and_reports_state() {
        let (_app, window) = mock_window();
        // 初始态：mock `is_maximized` 恒 false（未最大化）
        let before = window_is_maximized(window.clone()).expect("window_is_maximized 成功");
        assert!(!before.maximized, "mock 窗口初始未最大化");
        // toggle：未最大化 → maximize 分支 → 回执切换后状态 maximized: true
        let after = window_maximize(window.clone()).expect("window_maximize 成功");
        assert!(after.maximized, "toggle 后应回执 maximized: true");
        // 回执载荷 = MaximizedState（JSON 键恰为 maximized）
        let v = serde_json::to_value(&after).expect("MaximizedState 可序列化");
        let obj = v.as_object().expect("序列化为 JSON 对象");
        assert_eq!(obj.len(), 1);
        assert!(obj.contains_key("maximized"));
        // 实测边界（记录，非回滚）：mock 的 `is_maximized` 恒 `Ok(false)`，unmaximize 分支
        // （true→false）在 mock 下不可观测；窗口操作在 mock 下均返回 `Ok`（无 panic/Err）
        // ——未触发简报逃生口。
    }

    #[test]
    fn window_ok_shape_serializes() {
        let (_app, window) = mock_window();
        // WindowOk（minimize 回执）：JSON 键恰为 ok
        let ok = window_minimize(window.clone()).expect("window_minimize 成功");
        let v = serde_json::to_value(&ok).expect("WindowOk 可序列化");
        let obj = v.as_object().expect("序列化为 JSON 对象");
        assert_eq!(obj.len(), 1);
        assert!(obj.contains_key("ok"));
        assert_eq!(obj.get("ok").unwrap(), true);
        // MaximizedState（is_maximized 回执）：JSON 键恰为 maximized
        let state = window_is_maximized(window).expect("window_is_maximized 成功");
        let v = serde_json::to_value(&state).expect("MaximizedState 可序列化");
        let obj = v.as_object().expect("序列化为 JSON 对象");
        assert_eq!(obj.len(), 1);
        assert!(obj.contains_key("maximized"));
    }
}
