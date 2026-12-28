//! 揭示三路兜底纯状态机（spec D2，模块 2 Task 3）。
//!
//! 三路：① `Ready`——前端首帧就绪命令 ② `Timeout`——超时兜底 ③ `Load`——
//! 页面加载完成或失败。语义（D2 钉死）：**幂等汇聚、先到先显、余者 no-op**；
//! **加载失败也显示**（空白也比看不见强）；显示后 `REVEAL_ASSERT_MS` 再断言
//! 可见性自愈。两常数名与值不许改（`REVEAL_TIMEOUT_MS=10_000`、`REVEAL_ASSERT_MS=1_000`）。
//!
//! 纯逻辑零 tauri 依赖：显示动作与定时器经 [`RevealSink`] 注入，
//! 单测穷举三路 6 到达序（`reveal_tests`——测试模块名含 `reveal_`，
//! 使简报指定的 `cargo test --locked reveal_` 过滤器恰命中本组）。

/// 揭示超时兜底（spec D2 逐字：`REVEAL_TIMEOUT_MS=10_000`）。
pub const REVEAL_TIMEOUT_MS: u64 = 10_000;

/// 显示后自愈断言延迟（spec D2 逐字：`REVEAL_ASSERT_MS=1_000`）。
pub const REVEAL_ASSERT_MS: u64 = 1_000;

/// 揭示路径（三路之一，spec D2）。
///
/// `Load` 携带加载结果：**成败同显**（Err 分支由单测 `load_failure_still_reveals`
/// 钉死）；汇聚点对三路一视同仁（先到先显，payload 不参与判定）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevealPath {
    /// 路①：前端首帧就绪信号（`window_ready` 命令）。
    Ready,
    /// 路②：`REVEAL_TIMEOUT_MS` 超时兜底。
    Timeout,
    /// 路③：页面加载完成或失败（成败都触发）。
    Load(Result<(), String>),
}

/// 揭示动作注入口（回调/定时器注入——状态机零 tauri 依赖的实现手段）。
pub trait RevealSink {
    /// 显示窗口（三路汇聚的唯一显示动作）。
    fn show(&mut self);
    /// 注册显示后的自愈断言定时器（延迟 `delay_ms`，生产恒为 `REVEAL_ASSERT_MS`）。
    fn schedule_self_heal(&mut self, delay_ms: u64);
}

/// 三路汇聚状态（spec D2 幂等语义）：首路赢得一次显示并注册一次自愈断言，
/// 余路一律 no-op；纯逻辑零 tauri 依赖，可单测穷举 6 到达序。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RevealState {
    revealed: bool,
}

impl RevealState {
    /// 未揭示起步（窗口以 `visible:false` 创建，spec D1）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 是否已进入揭示态。
    pub fn is_revealed(&self) -> bool {
        self.revealed
    }

    /// 三路任一到达：首路触发 `show` 并**恰注册一次**自愈断言
    /// （延迟 `REVEAL_ASSERT_MS`）；已揭示则 no-op。返回本次是否为赢得显示的首路。
    ///
    /// 三路语义同权重（D2「加载完成或失败」与 Ready/Timeout 一律同显），
    /// 故 `path` 不参与判定——载荷仅作调用方标注（`let _` 消弃值告警）。
    pub fn trigger<S: RevealSink>(&mut self, path: RevealPath, sink: &mut S) -> bool {
        let _ = path;
        if self.revealed {
            return false;
        }
        self.revealed = true;
        sink.show();
        sink.schedule_self_heal(REVEAL_ASSERT_MS);
        true
    }

    /// 显示后 `REVEAL_ASSERT_MS` 的自愈断言：已揭示且不可见 → 再 `show`
    /// （不重复注册断言定时器）；可见或未揭示 → no-op。返回是否执行了再显示。
    pub fn self_heal_assert<S: RevealSink>(&mut self, visible: bool, sink: &mut S) -> bool {
        if self.revealed && !visible {
            sink.show();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod reveal_tests {
    use super::*;

    /// 记录型注入端：显示与自愈注册各自计数，供断言「恰一次」。
    struct RecordingSink {
        shows: usize,
        self_heal_delays: Vec<u64>,
    }

    impl RecordingSink {
        fn new() -> Self {
            Self {
                shows: 0,
                self_heal_delays: Vec::new(),
            }
        }
    }

    impl RevealSink for RecordingSink {
        fn show(&mut self) {
            self.shows += 1;
        }

        fn schedule_self_heal(&mut self, delay_ms: u64) {
            self.self_heal_delays.push(delay_ms);
        }
    }

    /// 三路样本（Ready / Timeout / Load(Ok)），按索引克隆供排列穷举。
    fn three_paths() -> [RevealPath; 3] {
        [
            RevealPath::Ready,
            RevealPath::Timeout,
            RevealPath::Load(Ok(())),
        ]
    }

    /// 三路（Ready/Timeout/Load）任意到达序（6 排列）→ 恰触发一次显示动作、
    /// 恰注册一次自愈断言（先到先显、余者 no-op，spec D2）。
    #[test]
    fn first_of_three_paths_wins_and_others_noop() {
        const PERMUTATIONS: [[usize; 3]; 6] = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        for order in PERMUTATIONS {
            let mut state = RevealState::new();
            let mut sink = RecordingSink::new();
            let paths = three_paths();
            let mut wins = 0usize;
            for idx in order {
                if state.trigger(paths[idx].clone(), &mut sink) {
                    wins += 1;
                }
            }
            assert_eq!(
                wins, 1,
                "任一到达序恰有一路赢得显示（首路 wins=true，余路 no-op）：{order:?}"
            );
            assert_eq!(sink.shows, 1, "任一到达序恰触发一次显示动作：{order:?}");
            assert_eq!(
                sink.self_heal_delays,
                [REVEAL_ASSERT_MS],
                "显示后恰注册一次自愈断言且延迟为 REVEAL_ASSERT_MS：{order:?}"
            );
        }
    }

    /// Load(Err) 路径 → 显示（加载失败也显示，空白也比看不见强，spec D2）。
    #[test]
    fn load_failure_still_reveals() {
        let mut state = RevealState::new();
        let mut sink = RecordingSink::new();
        let won = state.trigger(RevealPath::Load(Err("navigation failed".into())), &mut sink);
        assert!(
            won,
            "Load(Err) 作为首路必须赢得显示（spec D2：加载失败也显示）"
        );
        assert_eq!(sink.shows, 1, "加载失败路径必须触发显示动作");
        assert!(state.is_revealed(), "状态机进入已揭示态");
        // 幂等：失败路显示后再来一路（Ready）→ no-op，不重复显示
        let again = state.trigger(RevealPath::Ready, &mut sink);
        assert!(!again, "已揭示后余路一律 no-op");
        assert_eq!(sink.shows, 1, "余路 no-op 不得重复显示");
    }

    /// 显示后 1s 自愈断言恰注册一次，二次触发不再注册；
    /// 自愈断言本体：不可见 → 再显示（不注册新断言），可见 → no-op。
    #[test]
    fn self_heal_assert_schedules_once() {
        let mut state = RevealState::new();
        let mut sink = RecordingSink::new();
        state.trigger(RevealPath::Ready, &mut sink);
        state.trigger(RevealPath::Timeout, &mut sink);
        state.trigger(RevealPath::Load(Ok(())), &mut sink);
        assert_eq!(
            sink.self_heal_delays,
            [REVEAL_ASSERT_MS],
            "自愈断言恰注册一次（延迟 REVEAL_ASSERT_MS），余路触发不再注册"
        );

        let healed = state.self_heal_assert(false, &mut sink);
        assert!(healed, "已揭示但不可见时自愈必须再显示（spec D2 自愈）");
        assert_eq!(sink.shows, 2, "不可见 → 自愈再显示一次");

        let healed = state.self_heal_assert(true, &mut sink);
        assert!(!healed, "可见时自愈断言 no-op");
        assert_eq!(sink.shows, 2, "可见 → 不得重复显示");
        assert_eq!(
            sink.self_heal_delays.len(),
            1,
            "自愈再显示不得再次注册断言定时器（恰注册一次）"
        );
    }
}
