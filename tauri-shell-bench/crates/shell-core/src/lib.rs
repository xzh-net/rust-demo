//! 壳核心（业务无关，可整目录移植）。
//!
//! 对应 electron-shell-bench 的 `electron/shell/`：
//! - 窗口 / 托盘 / 更新器 / 单实例等壳标准件
//! - IPC 命令的唯一注册包装层（鉴权 + 校验 + 错误脱敏统一出口）
//! - 子进程托管（终局：智能体内核二进制的生命周期管理）
//! - 安全基线（capability 白名单、导航钉死、外链白名单）
//!
//! 边界：禁止依赖业务接线层（src-tauri）与前端源码（src/）——
//! 双守护的具体规则待 `docs/设计文档.md` 定义。
//!
//! 状态：结构占位，待 `docs/设计文档.md` 批准后实现。

mod app_info;
mod invoke;

pub use app_info::app_info;
pub use invoke::invoke;
