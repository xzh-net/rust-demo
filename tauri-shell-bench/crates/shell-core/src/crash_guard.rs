//! 崩溃限次重载纯函数（spec D3，模块 2 Task 4）。
//!
//! 语义（D3 钉死，由单测承载）：`CRASH_RELOAD_LIMIT=1`、**非 clean-exit 才重载**、
//! 达到限次即阻断。壳层崩溃事件接线按 D3 退路 (a) 延后（spike 实证见批次报告），
//! 本模块只交付纯计数语义。

/// 崩溃重载限次（spec D3 逐字：`CRASH_RELOAD_LIMIT=1`——只允许一次崩溃重载）。
pub const CRASH_RELOAD_LIMIT: u8 = 1;

/// 崩溃退出是否应触发重载（spec D3 纯计数语义，接线延后由本函数钉死行为）。
///
/// - **非 clean-exit 才重载**：`reason` 为 `"clean-exit"`（干净退出）→ 永远 `None`；
/// - **限次阻断**：`reloads >= CRASH_RELOAD_LIMIT`（=1）→ `None`；
/// - 限次内其余原因 → `Some(reloads + 1)`（返回**新计数**，调用方以之更新状态）。
///
/// **延迟 1s 语义（spec D3，接线时兑现）**：返回 `Some` 后调用方须**延迟 1 秒**
/// （与 [`crate::REVEAL_ASSERT_MS`]（`REVEAL_ASSERT_MS=1_000`）同值）再执行实际重载，
/// 避免崩溃风暴中窗口/页面抖动；本函数纯计数、不含定时，延迟由未来接线层
/// （壳层崩溃事件，D3 退路 (a) 延后部分）承担。
pub fn should_reload(reason: &str, reloads: u8) -> Option<u8> {
    if reason == "clean-exit" || reloads >= CRASH_RELOAD_LIMIT {
        None
    } else {
        Some(reloads + 1)
    }
}

#[cfg(test)]
mod crash_guard_tests {
    use super::*;

    /// 非 clean-exit 且限次内 → 返回新计数（reason=`"crashed"`、reloads=0 → `Some(1)`）。
    #[test]
    fn non_clean_exit_under_limit_reloads() {
        assert_eq!(
            should_reload("crashed", 0),
            Some(1),
            "非 clean-exit 且限次内必须重载并返回新计数"
        );
    }

    /// 已达限次（reloads=1）→ `None`（限次 1 挡住第二次重载）。
    #[test]
    fn limit_one_blocks_second() {
        assert_eq!(
            should_reload("crashed", 1),
            None,
            "CRASH_RELOAD_LIMIT=1：第二次崩溃必须被阻断"
        );
    }

    /// clean-exit → `None`（干净退出永不重载，限次内外皆然）。
    #[test]
    fn clean_exit_never_reloads() {
        assert_eq!(should_reload("clean-exit", 0), None, "干净退出永不重载");
    }
}
