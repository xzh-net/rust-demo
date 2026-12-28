//! `window_ready` 壳命令（spec D2 路径①：前端首帧就绪信号）+ 揭示三路运行时枢纽。
//!
//! 命令形态沿 `app_info` 先例：`#[tauri::command]` 泛型 + 统一入口
//! `crate::invoke::invoke("window", "ready", ...)`（A2 全限定形态）。
//!
//! 三路接线（模块 2 Task 3，spec D2）：`main.rs` setup 钩子起 10s 超时路、
//! `.on_page_load` 起加载路（成败都触发）、本命令起 Ready 路——三路全部汇入
//! [`RevealHub`]（tauri managed state），幂等汇聚、先到先显、余者 no-op；
//! 显示后 `REVEAL_ASSERT_MS` 自愈断言（见 [`crate::reveal`]）。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use shellbench_contract::{FrontendError, WindowOk};
use tauri::Manager;

use crate::reveal::{RevealPath, RevealSink, RevealState};

/// 揭示枢纽（tauri managed state）：三路汇聚的唯一运行时入口。
///
/// 泛型随运行时（生产 `Wry` / 探针 `MockRuntime`）；`Clone` = Arc 共享同一状态机
/// （setup 起超时路、命令起 Ready 路、页面加载起 Load 路，三者克隆同源）。
pub struct RevealHub<R: tauri::Runtime> {
    inner: Arc<RevealHubInner<R>>,
}

struct RevealHubInner<R: tauri::Runtime> {
    state: Arc<Mutex<RevealState>>,
    window: tauri::WebviewWindow<R>,
}

impl<R: tauri::Runtime> Clone for RevealHub<R> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<R: tauri::Runtime> RevealHub<R> {
    /// 以揭示窗口（conf `windows[0]`，label `main`，`visible:false` 起步）构建枢纽。
    pub fn new(window: tauri::WebviewWindow<R>) -> Self {
        Self {
            inner: Arc::new(RevealHubInner {
                state: Arc::new(Mutex::new(RevealState::new())),
                window,
            }),
        }
    }

    /// 三路任一入口：首路显示并注册自愈断言，余路 no-op（返回是否首路）。
    pub fn trigger(&self, path: RevealPath) -> bool {
        let mut sink = self.sink();
        self.inner
            .state
            .lock()
            .expect("RevealState 互斥锁中毒")
            .trigger(path, &mut sink)
    }

    /// 构造本调用的注入端（状态机锁外持有，锁内执行回调——回调不再回进状态机，无重入）。
    fn sink(&self) -> WindowSink<R> {
        WindowSink {
            state: Arc::clone(&self.inner.state),
            window: self.inner.window.clone(),
        }
    }
}

/// 生产注入端：`show` = 窗口显示；`schedule_self_heal` = 独立线程延迟断言可见性。
struct WindowSink<R: tauri::Runtime> {
    state: Arc<Mutex<RevealState>>,
    window: tauri::WebviewWindow<R>,
}

impl<R: tauri::Runtime> RevealSink for WindowSink<R> {
    fn show(&mut self) {
        // 显示失败只记不抛：REVEAL_ASSERT_MS 自愈断言会再试（spec D2 自愈）
        if let Err(e) = self.window.show() {
            eprintln!("shellbench:window:reveal show failed: {e}");
        }
    }

    fn schedule_self_heal(&mut self, delay_ms: u64) {
        let state = Arc::clone(&self.state);
        let window = self.window.clone();
        // 定时器注入 = 狿程 sleep（状态机零 tauri/零异步依赖，延迟值由状态机传入）
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(delay_ms));
            // 可见性查询失败按不可见处理（宁可多显示一次，显示幂等无害）
            let visible = window.is_visible().unwrap_or(false);
            let mut sink = WindowSink {
                state: Arc::clone(&state),
                window,
            };
            if let Ok(mut reveal) = state.lock() {
                if reveal.self_heal_assert(visible, &mut sink) {
                    eprintln!("shellbench:window:reveal self-heal re-show (was invisible)");
                }
            }
        });
    }
}

/// 前端首帧就绪信号（spec D2 路径①）：触发揭示 Ready 路
/// （幂等汇聚——首路显示、余路 no-op；就绪信号本身恒「送达即成功」）。
#[tauri::command]
pub fn window_ready<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<WindowOk, FrontendError> {
    crate::invoke::invoke("window", "ready", || {
        // try_state：枢纽未挂载（非标准启动路径）不 panic，ok=false 如实回报；
        // 挂载下无论是否首路均送达（余路 no-op 亦为 true，幂等语义）
        match app.try_state::<RevealHub<R>>() {
            Some(hub) => {
                hub.trigger(RevealPath::Ready);
                Ok(WindowOk { ok: true })
            }
            None => Ok(WindowOk { ok: false }),
        }
    })
}
