//! 统一入口 wrapper（spec §2.4）：traceId 生成、单行日志、错误脱敏出口。

use shellbench_contract::{new_trace_id, FrontendError, ShellError};

/// 全项目命令唯一入口（spec §2.4）。
///
/// 行为：`traceId = new_trace_id()`；Ok 透传；Err 打单行日志（竖井临时日志出口，
/// 模块 5 接管）后经 `FrontendError::from_shell(e, id)` 脱敏为四字段 DTO。
pub fn invoke<T>(
    scope: &str,
    action: &str,
    handler: impl FnOnce() -> Result<T, ShellError>,
) -> Result<T, FrontendError> {
    let trace_id = new_trace_id();
    match handler() {
        Ok(value) => Ok(value),
        Err(e) => {
            // 用 message()/cause() 访问器读取；cause 为原始内部文本，只进日志、不进 DTO
            let code = e.code();
            let msg = e.message();
            let cause = e.cause();
            eprintln!(
                "shellbench:{scope}:{action} trace={trace_id} code={code} msg={msg} cause={cause:?}"
            );
            Err(FrontendError::from_shell(e, trace_id))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn ok_passthrough() {
        let res = invoke("t", "a", || Ok::<_, ShellError>(42));
        assert_eq!(res.unwrap(), 42);
    }

    #[test]
    fn err_becomes_four_field_frontend_error() {
        let res: Result<(), _> = invoke("t", "a", || Err(ShellError::invalid_args("x")));
        let err = res.unwrap_err();
        // 日志行格式（"shellbench:{scope}:{action} trace= code= msg= cause="）
        // 以代码评审核对；此处断言错误出口的四字段 + code + traceId 8 位（简报预审裁定）。
        let v = serde_json::to_value(&err).expect("FrontendError 可序列化");
        let obj = v.as_object().expect("序列化为 JSON 对象");
        let keys: BTreeSet<&str> = obj.keys().map(|s| s.as_str()).collect();
        let expected: BTreeSet<&str> = ["code", "message", "traceId", "retryable"]
            .into_iter()
            .collect();
        assert_eq!(keys, expected, "FrontendError 序列化恰四字段");
        assert_eq!(obj["code"], "SHELL_INVALID_ARGS");
        let trace_id = obj["traceId"].as_str().expect("traceId 为字符串");
        assert_eq!(trace_id.len(), 8);
        assert!(trace_id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    }
}
