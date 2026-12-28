//! 契约层（业务无关，双侧共享的单一事实源）。
//!
//! 对应 electron-shell-bench 的 `shared/`：
//! - args / result 类型映射（`payloads`）
//! - 双层错误模型与出端 DTO（`error`）
//! - traceId / scrub 工具

mod error;
mod payloads;

pub use error::{new_trace_id, scrub, BackendCode, FrontendError, ShellError};
pub use payloads::{AppInfo, MaximizedState, PingResult, Platform, WindowOk};
