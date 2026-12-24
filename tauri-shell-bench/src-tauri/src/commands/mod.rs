//! `demo_ping` 业务占位命令（N1 例外，spec §3）——src-tauri 接线层第一个业务命令。
//!
//! 校验在闭包内执行（spec 五问五答）：`normalize_echo` → fail 故障注入开关 → 构造 `PingResult`。

use shellbench_contract::{BackendCode, FrontendError, PingResult, ShellError};
use shellbench_shell_core::invoke;

/// echo 归一化（独立可测）：缺省/`null` → `Ok(None)`（`"pong"` 由调用方映射）；
/// `Some(s)` 原样回显（含空串）；UTF-8 字节数 > 1024 → `SHELL_INVALID_ARGS`。
fn normalize_echo(echo: Option<String>) -> Result<Option<String>, ShellError> {
    if let Some(s) = &echo {
        if s.len() > 1024 {
            return Err(ShellError::invalid_args(format!(
                "demo:ping echo 超过 1024 字节上限（实际 {} 字节）",
                s.len()
            )));
        }
    }
    Ok(echo)
}

/// 当前时间 Unix epoch 毫秒（u64）。
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 业务占位命令（N1 例外，spec §3）：统一入口 `invoke("demo", "demo_ping", ...)`。
///
/// 闭包内顺序（spec 五问五答）：`normalize_echo` → fail 故障注入开关 → 构造 `PingResult`。
#[allow(dead_code)] // Task 6 generate_handler 接线前的临时豁免
#[tauri::command]
pub fn demo_ping(echo: Option<String>, fail: Option<bool>) -> Result<PingResult, FrontendError> {
    invoke("demo", "demo_ping", || {
        let echo = normalize_echo(echo)?;
        if fail.unwrap_or(false) {
            return Err(ShellError::new(
                BackendCode::BizDemoPingFailed,
                "demo:ping 故障注入触发",
                false,
            ));
        }
        Ok(PingResult {
            pong: echo.unwrap_or_else(|| "pong".into()),
            received_at: now_ms(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_none_defaults_to_pong() {
        // 缺省/`null` → Ok(None)；`"pong"` 由调用方映射（简报 Step 1）
        assert_eq!(normalize_echo(None).unwrap(), None);
        let r = demo_ping(None, None).unwrap();
        assert_eq!(r.pong, "pong");
    }

    #[test]
    fn echo_empty_string_passes_through() {
        // 空串原样回显（spec §3）
        assert_eq!(
            normalize_echo(Some(String::new())).unwrap(),
            Some(String::new())
        );
        let r = demo_ping(Some(String::new()), None).unwrap();
        assert_eq!(r.pong, "");
    }

    #[test]
    fn echo_1024_bytes_ok() {
        let echo = "a".repeat(1024);
        assert_eq!(normalize_echo(Some(echo.clone())).unwrap(), Some(echo));
    }

    #[test]
    fn echo_1025_bytes_rejected() {
        let err = normalize_echo(Some("a".repeat(1025))).unwrap_err();
        assert_eq!(err.code(), "SHELL_INVALID_ARGS");
    }

    #[test]
    fn received_at_is_epoch_ms() {
        assert!(now_ms() > 1_700_000_000_000);
    }
}
