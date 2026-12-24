//! 双层错误模型：内部 `ShellError`（带 cause）→ 出端 `FrontendError`（四字段 DTO）。
//!
//! - 出端 DTO 恒四字段 `{code, message, traceId, retryable}`，`cause` 永不序列化
//! - 后端错误码封闭表：`SHELL_INTERNAL` / `SHELL_INVALID_ARGS` / `BIZ_DEMO_PING_FAILED`

use serde::{Deserialize, Serialize};

/// 后端错误码封闭表（三值，见 spec §3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendCode {
    Internal,
    InvalidArgs,
    BizDemoPingFailed,
}

impl BackendCode {
    /// 封闭表全集：顺序固定，恰三项。
    pub const ALL: [BackendCode; 3] = [
        BackendCode::Internal,
        BackendCode::InvalidArgs,
        BackendCode::BizDemoPingFailed,
    ];

    /// 错误码字符串（封闭表，前缀 `shellbench:` 的错误名见前端映射）。
    pub fn as_str(&self) -> &'static str {
        match self {
            BackendCode::Internal => "SHELL_INTERNAL",
            BackendCode::InvalidArgs => "SHELL_INVALID_ARGS",
            BackendCode::BizDemoPingFailed => "BIZ_DEMO_PING_FAILED",
        }
    }
}

/// 内部错误（`cause` 仅内部保留，永不序列化）。
///
/// 注意：刻意**不**实现 `std::error::Error`，以免与
/// `impl<E: std::error::Error> From<E> for ShellError` 及标准库 reflexive `From` 相干性冲突。
#[derive(Debug, Clone)]
pub struct ShellError {
    code: BackendCode,
    message: String,
    retryable: bool,
    /// 原始错误文本，仅内部排障保留，永不序列化、不进 `FrontendError`。
    cause: Option<String>,
}

impl ShellError {
    pub fn new(code: BackendCode, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code,
            message: message.into(),
            retryable,
            cause: None,
        }
    }

    pub fn invalid_args(msg: impl Into<String>) -> Self {
        Self::new(BackendCode::InvalidArgs, msg, false)
    }

    pub fn code(&self) -> &'static str {
        self.code.as_str()
    }

    /// 错误文案（评审修复：Task 4 wrapper 日志消费）。
    pub fn message(&self) -> &str {
        &self.message
    }

    /// 原始错误文本（评审修复：Task 4 wrapper 日志消费），仅内部留证。
    pub fn cause(&self) -> Option<&str> {
        self.cause.as_deref()
    }
}

impl<E: std::error::Error> From<E> for ShellError {
    fn from(err: E) -> Self {
        let raw = err.to_string();
        Self {
            code: BackendCode::Internal,
            message: scrub(&raw),
            // 错误码表默认值（spec §3）：SHELL_INTERNAL → false；
            // 瞬态覆写（底层 IO/超时类 → true）按实例判定，由调用方 `ShellError::new` 给。
            retryable: false,
            cause: Some(raw),
        }
    }
}

/// 出端 DTO：恒四字段 `{code, message, traceId, retryable}`（camelCase）。
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FrontendError {
    code: String,
    message: String,
    trace_id: String,
    retryable: bool,
}

impl FrontendError {
    pub fn from_shell(e: ShellError, trace_id: String) -> Self {
        Self {
            code: e.code().to_string(),
            message: e.message,
            trace_id,
            retryable: e.retryable,
        }
    }
}

/// 脱敏：`USERPROFILE`/`HOME` 环境变量值替换为 `~`，再截断到 400 字符。
pub fn scrub(input: &str) -> String {
    let mut out = input.to_string();
    for var in ["USERPROFILE", "HOME"] {
        if let Ok(val) = std::env::var(var) {
            if !val.is_empty() {
                out = out.replace(&val, "~");
            }
        }
    }
    out.chars().take(400).collect()
}

/// 8 位小写 hex 的 traceId：`SystemTime` 纳秒低 32 位 xor `process::id()`。
pub fn new_trace_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    format!("{:08x}", nanos ^ std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn dto_serializes_four_fields_without_cause() {
        let e = ShellError::new(BackendCode::BizDemoPingFailed, "boom", true);
        let v = serde_json::to_value(FrontendError::from_shell(e, "abcd1234".into())).unwrap();
        let obj = v.as_object().unwrap();
        let keys: BTreeSet<&str> = obj.keys().map(|s| s.as_str()).collect();
        let expected: BTreeSet<&str> = ["code", "message", "traceId", "retryable"]
            .into_iter()
            .collect();
        assert_eq!(keys, expected);
        assert!(!obj.contains_key("cause"));
    }

    #[test]
    fn backend_code_table_is_closed() {
        assert_eq!(BackendCode::ALL.len(), 3);
        assert_eq!(BackendCode::ALL[0].as_str(), "SHELL_INTERNAL");
        assert_eq!(BackendCode::ALL[1].as_str(), "SHELL_INVALID_ARGS");
        assert_eq!(BackendCode::ALL[2].as_str(), "BIZ_DEMO_PING_FAILED");
    }

    #[test]
    fn from_std_error_maps_to_internal_and_scrubs() {
        fn run() -> Result<(), ShellError> {
            let profile = std::env::var("USERPROFILE").expect("USERPROFILE must be set");
            let err = std::io::Error::other(format!("failed to spawn under {profile}\\tool.exe"));
            Err::<(), _>(err)?;
            Ok(())
        }

        let e = run().unwrap_err();
        assert_eq!(e.code(), "SHELL_INTERNAL");
        let profile = std::env::var("USERPROFILE").expect("USERPROFILE must be set");
        assert!(
            e.message.contains('~'),
            "message should be scrubbed: {}",
            e.message
        );
        assert!(
            !e.message.contains(profile.as_str()),
            "raw home path must not leak: {}",
            e.message
        );
    }

    #[test]
    fn message_and_cause_accessors() {
        let plain = ShellError::new(BackendCode::Internal, "出错内容", false);
        assert_eq!(plain.message(), "出错内容");
        assert_eq!(plain.cause(), None);

        // 带 cause 的构造路径：测试模块同 crate，可直接构造结构体。
        let marker = "SECRET_CAUSE_MARKER";
        let with_cause = ShellError {
            code: BackendCode::Internal,
            message: "用户可见文案".into(),
            retryable: false,
            cause: Some(marker.into()),
        };
        assert_eq!(with_cause.message(), "用户可见文案");
        assert_eq!(with_cause.cause(), Some(marker));

        // cause 永不出端：四字段 DTO 序列化后不含 cause 值。
        let v =
            serde_json::to_value(FrontendError::from_shell(with_cause, "abcd1234".into())).unwrap();
        let obj = v.as_object().unwrap();
        assert!(obj.values().all(|f| !f.to_string().contains(marker)));
        assert!(
            !v.to_string().contains(marker),
            "cause must never reach the DTO: {v}"
        );
    }

    #[test]
    fn trace_id_is_8_hex() {
        let t = new_trace_id();
        assert_eq!(t.len(), 8);
        assert!(t.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    }
}
