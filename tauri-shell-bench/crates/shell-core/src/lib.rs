//! 壳核心（业务无关，可整目录移植）。
//!
//! 对应 electron-shell-bench 的 `electron/shell/`：
//! - 窗口 / 托盘 / 更新器 / 单实例等壳标准件
//! - IPC 命令的唯一注册包装层（鉴权 + 校验 + 错误脱敏统一出口）
//! - 子进程托管（终局：智能体内核二进制的生命周期管理）
//! - 安全基线（capability 白名单、导航钉死、外链白名单）
//!
//! 边界：禁止依赖业务接线层（src-tauri）与前端源码（src/）——
//! 双守护规则见 `docs/设计文档.md` T3（第一道 crate 依赖白名单 / 第二道探针测试），
//! T10 竖井验收落地边界探针（`src-tauri/src/boundary_probe.rs`：crate 方向 / 命令宏分布 / 统一入口）。
//!
//! 状态：已实现（统一入口 `invoke` + 壳命令 `app_info`/`window_ready` + 揭示三路
//! 纯状态机 `reveal` + 崩溃限次纯函数 `crash_guard`（接线延后，spec D3 退路 (a)），
//! 见各模块）。

mod app_info;
mod crash_guard;
mod invoke;
mod reveal;
mod window;
mod window_ready;
mod window_state;

pub use app_info::app_info;
pub use crash_guard::{should_reload, CRASH_RELOAD_LIMIT};
pub use invoke::invoke;
pub use reveal::{RevealPath, RevealSink, RevealState, REVEAL_ASSERT_MS, REVEAL_TIMEOUT_MS};
pub use window::{
    window_close, window_is_maximized, window_maximize, window_minimize, window_start_dragging,
};
pub use window_ready::{window_ready, RevealHub};
pub use window_state::{
    display_areas, fit_to_displays, load_state, load_state_with, restore_state,
    restore_then_reveal, sample_of, sanitize, save_state, to_logical, to_physical, track,
    track_window_state, Clock, Debounce, DisplayArea, RawFields, RawInput, Scheduler, StopHandle,
    TrackEvent, TrackOutcome, TrackState, Window, WindowSample, WindowState, SAVE_DEBOUNCE_MS,
};
