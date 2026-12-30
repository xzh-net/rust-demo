//! 窗口状态持久化（模块 3 Task 1 纯函数核心 + Task 2 I/O 层）。
//!
//! 纯函数核心（零 tauri 依赖、纯数据进出）：
//! - [`sanitize`]：磁盘侧任意输入 → 合法 [`WindowState`]——字段级降级，
//!   宽高夹 `[960×640 .. 10_000]`、坐标夹 `±20_000`、`maximized` 严格 `true`、
//!   缺坐标省略（交系统定位）；绝不 panic、绝不整体抛错。
//! - [`fit_to_displays`]：加载时矩形与任一显示器工作区不相交 → 丢 x/y（系统居中）、
//!   尺寸保留；无坐标 = 不判定原样（防跨屏跑飞）。
//! - [`to_logical`] / [`to_physical`]：物理像素 ↔ 逻辑 DIP 换算（判定统一在逻辑
//!   空间，跨 DPI 不漂移）。
//! - [`track`]：last-normal 状态机——普通态事件记录还原 bounds，最大化态产出
//!   「last-normal + maximized:true」，最小化守卫期间不捕获任何字段。
//!
//! I/O 层（`std::fs` + 注入时钟/调度）：
//! - [`load_state`] / [`load_state_with`]：读三分支兜底——不存在静默、读/解析失败
//!   记日志回落、越界字段经 [`sanitize`] 夹紧，再 [`fit_to_displays`] 防跑飞；
//! - [`save_state`]：原子写（`create_new` 临时文件 + rename，失败清理不留垃圾）；
//! - [`Debounce`]：`400ms` 防抖合并（滑动续期）、立即写、stop 取消——时钟与调度
//!   注入，零真实 sleep（测试确定性）。
//!
//! 接线层（模块 3 Task 3，spec D6/D7）：
//! - [`restore_then_reveal`]：启动编排严格 `load → apply → reveal`（Focus 1，
//!   恢复发生在揭示三路之前，用户永不见窗口跳变）；
//! - [`restore_state`] / [`sample_of`] / [`display_areas`]：tauri 窗口侧应用、
//!   采样（最小化守卫先于坐标读取）与显示器工作区逻辑化；
//! - [`track_window_state`]：事件订阅 → [`TrackEvent`] → [`TrackState`] 状态机 +
//!   防抖/立即写双路径（`is_minimized()` 守卫全程生效，硬交接①载荷为空即跳过）。
//!
//! 常数逐字：下限 `960×640`、上限 `10_000`、坐标夹 `±20_000`、防抖 `400ms`、
//! 读回落默认 `1280×800 / maximized:false`（回落值属 I/O 层 `default_state`）。

/// 宽度下限（逐字：`960`）。
const MIN_WIDTH: i32 = 960;
/// 高度下限（逐字：`640`）。
const MIN_HEIGHT: i32 = 640;
/// 宽高上限（逐字：`10_000`）。
const MAX_DIMENSION: i32 = 10_000;
/// 坐标绝对值上限（逐字：`20_000`）。
const MAX_POSITION: i32 = 20_000;

/// 窗口状态（逻辑坐标 DIP）。
///
/// `x`/`y` 要么双双有值、要么双双 `None`（`None` = 交系统定位）——
/// [`sanitize`] 保证该不变式，[`fit_to_displays`] 丢坐标时也成对丢弃。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowState {
    /// 逻辑 X（缺省 = 系统定位）。
    pub x: Option<i32>,
    /// 逻辑 Y（缺省 = 系统定位）。
    pub y: Option<i32>,
    /// 宽（sanitize 后恒在 `[960, 10_000]`）。
    pub width: i32,
    /// 高（sanitize 后恒在 `[640, 10_000]`）。
    pub height: i32,
    /// 最大化标记（仅严格 `true` 恢复，「非 true 即 false」）。
    pub maximized: bool,
}

/// 对象输入的逐字段松散值：缺失与非数值同结局，故统一表达为 `Option<f64>`
/// （`None` 含「缺失 / 非数值 / NaN / Inf」，[`sanitize`] 再做有限性过滤）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RawFields {
    /// 松散 X。
    pub x: Option<f64>,
    /// 松散 Y。
    pub y: Option<f64>,
    /// 松散宽。
    pub width: Option<f64>,
    /// 松散高。
    pub height: Option<f64>,
    /// 松散最大化：仅 `Some(true)` 视为最大化（严格 `true`；
    /// 非布尔值在解析边界归一为 `None`）。
    pub maximized: Option<bool>,
}

/// [`sanitize`] 的输入整体形态。
///
/// 非对象形态（null / 布尔 / 数值 / 字符串 / 数组）→ 整体逐字回落 `fallback`；
/// [`RawInput::Object`] → 逐字段降级。形态判定在本层完成，
/// 字段抽取结果由调用方（I/O 层解析边界）归一进 [`RawFields`]。
#[derive(Debug, Clone, PartialEq)]
pub enum RawInput {
    /// 整体为 null。
    Null,
    /// 整体为布尔。
    Bool,
    /// 整体为数值（含 NaN/Inf 语义）。
    Number,
    /// 整体为字符串。
    Str,
    /// 整体为数组。
    Array,
    /// 对象：逐字段降级。
    Object(RawFields),
}

/// 有限数值 → 取整 `i32`：`NaN` / `Inf` / 缺失 → `None`
/// （有限性过滤先于夹紧——Inf 绝不夹成上限）。
///
/// 超出 `i32` 范围的有限值经 `as` 转换饱和到 `i32::MIN/MAX`，
/// 随后被夹紧吸收——全程不 panic。
fn finite_int(value: Option<f64>) -> Option<i32> {
    value.filter(|v| v.is_finite()).map(|v| v.round() as i32)
}

/// 任意输入 → 合法 [`WindowState`]：字段级降级，绝不整体抛错、绝不 panic。
///
/// - 整体非对象（[`RawInput`] 的非 `Object` 变体）→ `fallback` **逐字**返回
///   （含坐标——整体回落不走字段级省略）；
/// - 对象：宽高各字段独立降级——非有限/缺失 → 回落 `fallback` 对应值，
///   否则夹紧到 `[960×640 .. 10_000]`；
/// - `x`/`y` 必须同时为有限值才写入（缺一或含 NaN/Inf → 双双省略，
///   已有值再夹紧到 `±20_000`）；
/// - `maximized` 仅 `Some(true)` → `true`（严格 `true`）。
///
/// `fallback` 由调用方保证合法，本函数原样采用（不二次夹紧）。
pub fn sanitize(input: &RawInput, fallback: &WindowState) -> WindowState {
    let fields = match input {
        RawInput::Object(fields) => fields,
        _ => return fallback.clone(),
    };
    let width = finite_int(fields.width)
        .map(|v| v.clamp(MIN_WIDTH, MAX_DIMENSION))
        .unwrap_or(fallback.width);
    let height = finite_int(fields.height)
        .map(|v| v.clamp(MIN_HEIGHT, MAX_DIMENSION))
        .unwrap_or(fallback.height);
    let (x, y) = match (finite_int(fields.x), finite_int(fields.y)) {
        (Some(x), Some(y)) => (
            Some(x.clamp(-MAX_POSITION, MAX_POSITION)),
            Some(y.clamp(-MAX_POSITION, MAX_POSITION)),
        ),
        _ => (None, None),
    };
    WindowState {
        x,
        y,
        width,
        height,
        maximized: fields.maximized == Some(true),
    }
}

/// 物理像素 → 逻辑 DIP（`物理 ÷ scale_factor`）。
///
/// `scale` 非正或非有限 → 原值返回（防御降级：绝不产生 inf/NaN 坐标）。
pub fn to_logical(physical: f64, scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        physical / scale
    } else {
        physical
    }
}

/// 逻辑 DIP → 物理像素（`逻辑 × scale_factor`）。
/// `scale` 防御语义同 [`to_logical`]。
pub fn to_physical(logical: f64, scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        logical * scale
    } else {
        logical
    }
}

/// 显示器工作区矩形。
///
/// 传入 [`fit_to_displays`] 前须已换算到**逻辑 DIP 空间**
/// （物理工作区经 [`DisplayArea::to_logical`]）——相交判定统一在逻辑空间。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayArea {
    /// 逻辑 X。
    pub x: i32,
    /// 逻辑 Y。
    pub y: i32,
    /// 逻辑宽。
    pub width: i32,
    /// 逻辑高。
    pub height: i32,
}

impl DisplayArea {
    /// 物理像素工作区 → 逻辑 DIP 工作区（相交判定前的统一换算，
    /// 分量经 [`to_logical`] 后取整到像素）。
    pub fn to_logical(&self, scale: f64) -> DisplayArea {
        DisplayArea {
            x: to_logical(self.x as f64, scale).round() as i32,
            y: to_logical(self.y as f64, scale).round() as i32,
            width: to_logical(self.width as f64, scale).round() as i32,
            height: to_logical(self.height as f64, scale).round() as i32,
        }
    }
}

/// 防跨屏跑飞：矩形与任一工作区相交（至少露出一个像素）→ 原样；
/// 不相交 → 丢 x/y（交系统居中）、尺寸与 maximized 保留；
/// **无坐标（x/y 缺一）→ 不判定、原样**（交系统定位的窗口无需裁决）。
///
/// 边缘恰好相切不算相交（严格不等式）。
pub fn fit_to_displays(state: &WindowState, displays: &[DisplayArea]) -> WindowState {
    let (x, y) = match (state.x, state.y) {
        (Some(x), Some(y)) => (x, y),
        _ => return state.clone(),
    };
    let right = x + state.width;
    let bottom = y + state.height;
    let visible = displays.iter().any(|area| {
        x < area.x + area.width && right > area.x && y < area.y + area.height && bottom > area.y
    });
    if visible {
        return state.clone();
    }
    WindowState {
        x: None,
        y: None,
        width: state.width,
        height: state.height,
        maximized: state.maximized,
    }
}

/// last-normal 跟踪状态（状态机的全部记忆）。
///
/// 落盘载荷只信这两样——最小化守卫期间不读窗口当前坐标。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TrackState {
    /// 最近一次普通态事件捕获的 bounds（最大化期间不更新）。
    pub last_normal: Option<WindowState>,
    /// 最后已知的 maximize 状态（最小化期间不更新——守卫跳过变化检测）。
    pub last_maximized: bool,
}

/// 窗口事件采样（接线层查询窗口后归一的纯数据输入）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowSample {
    /// 当前 bounds——`minimized` 期间可能含垃圾坐标，由守卫整体忽略。
    pub bounds: WindowState,
    /// 查询到的 `is_maximized()`。
    pub maximized: bool,
    /// 查询到的 `is_minimized()`。
    pub minimized: bool,
}

/// [`track`] 的结果：新状态 + 本次落盘载荷 + 降级标记。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackOutcome {
    /// 事件后的新跟踪状态（`minimized` 守卫期间与入参逐字相等）。
    pub state: TrackState,
    /// 本次事件对应的落盘载荷；最小化守卫期间且无 last-normal → `None`
    /// （无可信数据，跳过本次写）。
    pub payload: Option<WindowState>,
    /// `true` = 无 last-normal 却需落最大化态 → 如实降级为当前尺寸
    /// （可观测标记/日志位，调用方据此记日志）。
    pub degraded: bool,
}

/// last-normal 状态机（纯函数）：给定跟踪状态与本次事件采样，
/// 返回新状态与本次落盘载荷。三条语义：
///
/// - **普通态**（非最大化、非最小化）：捕获当前 bounds 为 last-normal
///   （`maximized` 归一为 `false`），产出 = 当前 bounds；
/// - **最大化态**：不更新 last-normal，产出 = last-normal + `maximized:true`；
///   无 last-normal → 降级：仅当前尺寸（无坐标）+ `maximized:true`，`degraded=true`；
/// - **最小化守卫**（`minimized=true`）：**不更新任何字段**——样本里的垃圾坐标
///   与 `is_maximized()` 复位一律忽略，产出 = last-normal + 最后已知 maximize 态；
///   无 last-normal → `None`（无可信载荷，绝不读当前坐标）。
pub fn track(state: &TrackState, sample: &WindowSample) -> TrackOutcome {
    if sample.minimized {
        let payload = state.last_normal.as_ref().map(|normal| WindowState {
            maximized: state.last_maximized,
            ..normal.clone()
        });
        return TrackOutcome {
            state: state.clone(),
            payload,
            degraded: false,
        };
    }
    let mut next = state.clone();
    if sample.maximized {
        next.last_maximized = true;
        let (payload, degraded) = match &next.last_normal {
            Some(normal) => (
                Some(WindowState {
                    maximized: true,
                    ..normal.clone()
                }),
                false,
            ),
            None => (
                Some(WindowState {
                    x: None,
                    y: None,
                    width: sample.bounds.width,
                    height: sample.bounds.height,
                    maximized: true,
                }),
                true,
            ),
        };
        TrackOutcome {
            state: next,
            payload,
            degraded,
        }
    } else {
        let captured = WindowState {
            maximized: false,
            ..sample.bounds.clone()
        };
        let payload = Some(captured.clone());
        next.last_maximized = false;
        next.last_normal = Some(captured);
        TrackOutcome {
            state: next,
            payload,
            degraded: false,
        }
    }
}

// ---------- I/O 层（模块 3 Task 2） ----------

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 防抖窗口（逐字 `400` ms）：move/resize 合并落盘的间隔。
pub const SAVE_DEBOUNCE_MS: u64 = 400;

/// 注入时钟：单调毫秒读数。
///
/// 生产注入真实时钟、测试注入假时钟——防抖全程零真实 sleep（测试确定性）。
pub trait Clock {
    /// 当前时刻（毫秒，单调）。
    fn now_ms(&self) -> u64;
}

/// 注入调度：到期唤醒的登记与撤销。
///
/// 生产注入真实定时器（唤醒后调用 [`Debounce::due`]），测试注入记录型假调度。
pub trait Scheduler {
    /// 登记 `deadline_ms` 的到期唤醒（重复登记 = 滑动续期，覆盖前值）。
    fn arm(&mut self, deadline_ms: u64);
    /// 撤销当前登记的到期唤醒。
    fn cancel(&mut self);
}

/// pending 唤醒：到期时刻与合并载荷同生共死（结构保证不变式，调用方见不到半态）。
struct Pending {
    /// 落盘时刻（注入时钟域）。
    deadline: u64,
    /// 合并期间不断更新的最新载荷。
    payload: WindowState,
}

/// 400ms 防抖落盘结构（时序只此一家，落盘动作经 writer 注入）：
///
/// - [`schedule`](Debounce::schedule)（move/resize）：滑动续期合并——连发只在
///   末次事件 `+400ms` 落一次；
/// - [`due`](Debounce::due)：到期唤醒 → 落最近一次载荷（一次即清，不重复）；
/// - [`persist_now`](Debounce::persist_now)（maximize 变化 / CloseRequested）：
///   先取消 pending（防双写）再同步落终态；
/// - [`stop`](Debounce::stop)：停止跟踪 → 取消 pending（不落盘）。
pub struct Debounce<C, S, W> {
    clock: C,
    scheduler: S,
    writer: W,
    pending: Option<Pending>,
}

impl<C, S, W> Debounce<C, S, W>
where
    C: Clock,
    S: Scheduler,
    W: FnMut(&WindowState),
{
    /// 注入时钟、调度与落盘动作。
    pub fn new(clock: C, scheduler: S, writer: W) -> Self {
        Self {
            clock,
            scheduler,
            writer,
            pending: None,
        }
    }

    /// 事件到达：更新载荷并把唤醒续期到 `now + 400ms`（滑动合并）。
    pub fn schedule(&mut self, payload: &WindowState) {
        let deadline = self.clock.now_ms() + SAVE_DEBOUNCE_MS;
        self.pending = Some(Pending {
            deadline,
            payload: payload.clone(),
        });
        self.scheduler.arm(deadline);
    }

    /// 到期检查（唤醒路径调用）：已到 `deadline` → 落盘载荷并清 pending，返回 `true`；
    /// 未到期或无 pending → `false`，不落盘。
    pub fn due(&mut self) -> bool {
        let now = self.clock.now_ms();
        match self.pending.take() {
            Some(pending) if now >= pending.deadline => {
                (self.writer)(&pending.payload);
                true
            }
            other => {
                self.pending = other;
                false
            }
        }
    }

    /// 立即写路径：先取消 pending 唤醒（防双写），再同步落 `payload`（终态）。
    /// 返回是否有 pending 被取消。
    pub fn persist_now(&mut self, payload: &WindowState) -> bool {
        let had_pending = self.cancel_pending();
        (self.writer)(payload);
        had_pending
    }

    /// 停止跟踪：取消 pending 唤醒、不落盘。返回是否有 pending 被取消。
    pub fn stop(&mut self) -> bool {
        self.cancel_pending()
    }

    /// 是否仍有 pending 唤醒（诊断/断言用）。
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// 结构内共用：撤销 pending（有 pending 才登记撤销）。
    fn cancel_pending(&mut self) -> bool {
        let had_pending = self.pending.take().is_some();
        if had_pending {
            self.scheduler.cancel();
        }
        had_pending
    }
}

/// 读回落默认（逐字 `1280×800` / `maximized:false`，无坐标 = 交系统定位）：
/// 读路径三分支兜底的统一回落值，与 conf 初始窗口对齐。
fn default_state() -> WindowState {
    WindowState {
        x: None,
        y: None,
        width: 1280,
        height: 800,
        maximized: false,
    }
}

/// JSON 值 → [`RawInput`]（解析边界映射，判定逻辑一律由 [`sanitize`] 承载）。
///
/// 六形态一一对应；对象逐字段抽取——数值经 `as_f64`（非数值/缺失 → `None`，
/// 与字段层「缺失 ≡ 非数值」结局等价），`maximized` 归一为 `as_bool`
/// （非布尔 → `None`，严格 `true` 语义在 [`sanitize`]）。
fn json_to_raw(value: &serde_json::Value) -> RawInput {
    use serde_json::Value;
    match value {
        Value::Null => RawInput::Null,
        Value::Bool(_) => RawInput::Bool,
        Value::Number(_) => RawInput::Number,
        Value::String(_) => RawInput::Str,
        Value::Array(_) => RawInput::Array,
        Value::Object(map) => RawInput::Object(RawFields {
            x: map.get("x").and_then(Value::as_f64),
            y: map.get("y").and_then(Value::as_f64),
            width: map.get("width").and_then(Value::as_f64),
            height: map.get("height").and_then(Value::as_f64),
            maximized: map.get("maximized").and_then(Value::as_bool),
        }),
    }
}

/// 读兜底三分支（D4⑥）：不存在 → 静默默认；读/解析失败 → 记日志回落默认；
/// 合法输入 → [`sanitize`] 字段级夹紧 → [`fit_to_displays`] 防跑飞。
///
/// 日志出口见 [`load_state_with`]（本函数用默认 `eprintln` 出口）。
pub fn load_state(path: &Path, displays: &[DisplayArea]) -> WindowState {
    load_state_with(path, displays, &mut |msg: &str| {
        eprintln!("shellbench:window:state {msg}");
    })
}

/// [`load_state`] 的可注入日志形态（`warn` = 日志位/回调，测试据此观测；`msg` 为失败原因）。
///
/// 分支口径：`NotFound`（含父目录缺失）**静默**；其余读失败与 JSON 解析失败**记日志**；
/// 解析成功但整体非对象 = 合法输入（[`RawInput`] 形态回落），不记日志。
pub fn load_state_with(
    path: &Path,
    displays: &[DisplayArea],
    warn: &mut dyn FnMut(&str),
) -> WindowState {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return default_state(),
        Err(err) => {
            warn(&format!("state read failed, fallback to default: {err}"));
            return default_state();
        }
    };
    let value: serde_json::Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(err) => {
            warn(&format!("state parse failed, fallback to default: {err}"));
            return default_state();
        }
    };
    fit_to_displays(&sanitize(&json_to_raw(&value), &default_state()), displays)
}

/// 原子落盘（D4⑤）：`create_new` 临时文件（pid+nonce 唯一名）+ `rename` 覆盖——
/// 读者只见完整旧文件或完整新文件；失败清理临时文件（不留垃圾）。
///
/// 父目录不存在则创建；坐标缺省省略字段（D4①）。
pub fn save_state(path: &Path, state: &WindowState) -> io::Result<()> {
    if let Some(dir) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(dir)?;
    }
    let payload = state_to_json(state).to_string();
    let tmp = tmp_path(path);
    let result = (|| {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(payload.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// 状态 → JSON 对象（字段 `x?/y?/width/height/maximized`，坐标缺省省略字段）。
fn state_to_json(state: &WindowState) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    if let Some(x) = state.x {
        map.insert("x".into(), serde_json::Value::from(x));
    }
    if let Some(y) = state.y {
        map.insert("y".into(), serde_json::Value::from(y));
    }
    map.insert("width".into(), serde_json::Value::from(state.width));
    map.insert("height".into(), serde_json::Value::from(state.height));
    map.insert("maximized".into(), serde_json::Value::from(state.maximized));
    serde_json::Value::Object(map)
}

/// 临时文件路径：同目录 + `.{文件名}.{pid}-{nonce}.tmp`（pid+nonce 防冲突）。
fn tmp_path(path: &Path) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let mut name = path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_else(|| "window-state.json".into());
    name.push(format!(".{}-{nonce}.tmp", std::process::id()));
    path.with_file_name(name)
}

// ---------- 接线层（模块 3 Task 3，spec D6/D7） ----------

use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread;
use std::time::{Duration, Instant};

/// 落盘动作（注入 [`Debounce`]）：生产 = [`save_state`]；测试 = 记账 + 落盘。
type Writer = Box<dyn FnMut(&WindowState) + Send>;

/// 归一窗口事件（窗口事件 → 跟踪状态机的唯一输入形态；样本在事件到达时查询）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackEvent {
    /// `Resized`/`Moved`：防抖落盘的触发源；`is_maximized()` 相对变化 → 立即写
    /// （spec D6 推导触发源——Tauri 无原生 maximize 事件）。
    Bounds(WindowSample),
    /// `CloseRequested`：**同步立即写**（先写后任何 `prevent_close`，为模块 6
    /// 「关闭到托盘」留正确性，spec D6/R4）。
    Close(WindowSample),
}

/// 接线层窗口能力（模块 3 Task 3 的最小依赖面；真机 = tauri 窗口，测试 = 假窗口）。
///
/// 与 `tauri::Window` 无关——本 trait 只为让跟踪接线可在零窗口环境下单测
/// （mock 承载性见 `mock_runtime_window_carrier_probe`：mock 不投递窗口事件）。
pub trait Window {
    /// 订阅归一事件：实现负责原始事件 → [`TrackEvent`] 映射与样本查询时机
    /// （tao 在最小化时照发 `Moved(-32000)`，故样本查询先问 `is_minimized()`，
    /// 见 [`sample_of`] 的守卫）。
    fn subscribe<F: Fn(TrackEvent) + Send + 'static>(&self, handler: F);
}

/// 跟踪句柄：显式 [`stop`](StopHandle::stop) 才停止跟踪。
///
/// **析构不停止**——订阅与到期唤醒独立存活（跟踪随窗口生命周期），
/// 句柄可安全丢弃（`main.rs` setup 即如此）。
pub struct StopHandle {
    /// 核心弱引用环的强端之一（另一端 = 事件订阅闭包）。
    core: Arc<Mutex<LiveTracker>>,
}

impl StopHandle {
    /// 停止跟踪：取消 pending 唤醒（不落盘），此后事件与到期一律 no-op。
    pub fn stop(&self) {
        self.core
            .lock()
            .expect("window state tracker 互斥锁中毒")
            .stop();
    }
}

/// 生产时钟（单调毫秒、进程级原点——时钟读数与到期唤醒同源）。
struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        ORIGIN.get_or_init(Instant::now).elapsed().as_millis() as u64
    }
}

/// 生产调度（防抖到期唤醒）：每次 `arm` 起线程睡到 deadline，醒来锁核心做到期检查。
///
/// `cancel` 刻意 no-op——陈旧唤醒无害（[`Debounce::due`] 自带 deadline/pending
/// 双守门，取消后唤醒恒 `false`），无需撤销线程；核心以 [`Weak`] 持有，
/// 不构成引用环。
struct WakeScheduler {
    /// 核心弱引用（`arm` 时升级为强引用执行到期检查）。
    core: Weak<Mutex<LiveTracker>>,
}

impl Scheduler for WakeScheduler {
    fn arm(&mut self, deadline_ms: u64) {
        let core = Weak::clone(&self.core);
        thread::spawn(move || {
            let clock = SystemClock;
            // 睡到 deadline（循环防早醒；sleep 保证至少睡满剩余时长）
            loop {
                let now = clock.now_ms();
                if now >= deadline_ms {
                    break;
                }
                thread::sleep(Duration::from_millis(deadline_ms - now));
            }
            if let Some(core) = core.upgrade() {
                core.lock().expect("window state tracker 互斥锁中毒").due();
            }
        });
    }

    fn cancel(&mut self) {
        // 陈旧唤醒无害（due 对已清/未到期 pending 恒 false）——不撤销线程
    }
}

/// 跟踪核心（时钟/调度/落盘全部注入）：`TrackState` 状态机 + 防抖落盘的胶水。
struct Tracker<C, S> {
    /// last-normal 状态机记忆（种子 = 已应用的恢复状态）。
    track: TrackState,
    /// 400ms 防抖 + 立即写双路径。
    debounce: Debounce<C, S, Writer>,
    /// `stop()` 后置位：事件与到期一律 no-op。
    stopped: bool,
}

/// 生产核心形态（`track_window_state` 用）。
type LiveTracker = Tracker<SystemClock, WakeScheduler>;

impl<C, S> Tracker<C, S>
where
    C: Clock,
    S: Scheduler,
{
    /// 以「已应用的恢复状态」播种：`last_normal` = 恢复的 normal bounds、
    /// `last_maximized` = 恢复的最大化标记——首个最大化事件据此产出与文件同值的
    /// 载荷（否则降级写会把坐标冲掉），也把恢复态纳入 maximize 变化检测基线。
    fn new(clock: C, scheduler: S, restored: &WindowState, writer: Writer) -> Self {
        Self {
            track: TrackState {
                last_normal: Some(restored.clone()),
                last_maximized: restored.maximized,
            },
            debounce: Debounce::new(clock, scheduler, writer),
            stopped: false,
        }
    }

    /// 单事件处理（全路径受 `is_minimized()` 守卫与 `stopped` 双控）：
    ///
    /// - `Bounds`：maximize **相对变化** → [`persist_now`](Debounce::persist_now)
    ///   立即写（D6 推导触发源）；否则 → [`schedule`](Debounce::schedule) 400ms 防抖；
    /// - `Close`：同步立即终态写（先写后任何 `prevent_close`）；
    /// - 载荷 `None`（守卫期且无 last-normal）→ **跳过不写**（硬交接①：
    ///   绝不拿垃圾数据写盘）。
    fn on_event(&mut self, event: TrackEvent) {
        if self.stopped {
            return;
        }
        let sample = match &event {
            TrackEvent::Bounds(sample) | TrackEvent::Close(sample) => sample,
        };
        let prev_maximized = self.track.last_maximized;
        let outcome = track(&self.track, sample);
        self.track = outcome.state;
        if outcome.degraded {
            eprintln!("shellbench:window:state no last-normal, degraded to current size");
        }
        let payload = match outcome.payload {
            Some(payload) => payload,
            None => return, // 守卫期无 last-normal：无可信载荷，跳过本次写
        };
        match event {
            TrackEvent::Close(_) => {
                // 同步立即写：取消 pending（防双写）后落终态
                self.debounce.persist_now(&payload);
            }
            TrackEvent::Bounds(_) => {
                if self.track.last_maximized != prev_maximized {
                    self.debounce.persist_now(&payload); // maximize 相对变化 → 立即写
                } else {
                    self.debounce.schedule(&payload); // move/resize → 400ms 防抖
                }
            }
        }
    }

    /// 到期检查（唤醒线程路径）：未到期/无 pending/已停止 → `false`。
    fn due(&mut self) -> bool {
        if self.stopped {
            return false;
        }
        self.debounce.due()
    }

    /// 停止跟踪：取消 pending 唤醒（不落盘）并拒绝后续事件。
    fn stop(&mut self) {
        self.stopped = true;
        self.debounce.stop();
    }

    /// 是否仍有 pending 唤醒（测试断言用）。
    #[cfg(test)]
    fn is_pending(&self) -> bool {
        self.debounce.is_pending()
    }
}

/// 启动编排（spec D6 接入点 / Focus 1）：`load` → `apply`（Logical 位置/尺寸 +
/// `maximized` 则 `maximize()`）→ `reveal` **严格序**——揭示三路在恢复完成之后
/// 才可能触发，用户永不见窗口跳变。返回已应用状态（供跟踪层播种 last-normal）。
pub fn restore_then_reveal<L, A, R>(load: L, apply: A, reveal: R) -> WindowState
where
    L: FnOnce() -> WindowState,
    A: FnOnce(&WindowState),
    R: FnOnce(),
{
    let state = load();
    apply(&state);
    reveal();
    state
}

/// 把恢复状态应用到窗口（spec D5：位置/尺寸走 **Logical** 坐标；`maximized` 则
/// `maximize()`——顺序钉死在位置/尺寸之后，还原 bounds 才是 normal bounds）。
///
/// 任一调用失败只记日志不抛——启动绝不因窗口状态恢复而中断（读路径全兜底同口径）。
pub fn restore_state<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>, state: &WindowState) {
    if let (Some(x), Some(y)) = (state.x, state.y) {
        if let Err(err) = window.set_position(tauri::LogicalPosition::new(x as f64, y as f64)) {
            eprintln!("shellbench:window:state set_position failed: {err}");
        }
    }
    if let Err(err) = window.set_size(tauri::LogicalSize::new(
        state.width as f64,
        state.height as f64,
    )) {
        eprintln!("shellbench:window:state set_size failed: {err}");
    }
    if state.maximized {
        if let Err(err) = window.maximize() {
            eprintln!("shellbench:window:state maximize failed: {err}");
        }
    }
}

/// 当前窗口样本（接线层查询：`is_minimized()` 先行，最小化期间**不读坐标**
/// ——tao 照发 `Moved(-32000)`，占位字段由 [`track`] 守卫整体忽略）。
///
/// 读法与写法严格配对（S1 真机实测，防往返漂移）：位置读 **outer**（配
/// `set_position` → tao `set_outer_position`，实测往返零损）、尺寸读 **inner**
/// （配 `set_size` → tao `set_inner_size`；Windows 实测 inner≠outer——
/// `decorations:false` 下仍有 18×9 物理像素框，读 outer 会每轮放大 ~1.1%）。
///
/// 任一查询失败（窗口销毁中等）→ `None` = 本事件整体跳过（不采信半份样本）。
pub fn sample_of<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) -> Option<WindowSample> {
    let minimized = window.is_minimized().ok()?;
    let maximized = window.is_maximized().ok()?;
    if minimized {
        return Some(WindowSample {
            bounds: WindowState {
                x: None,
                y: None,
                width: 0,
                height: 0,
                maximized: false,
            },
            maximized,
            minimized: true,
        });
    }
    let scale = window.scale_factor().ok()?;
    let position = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    Some(WindowSample {
        bounds: WindowState {
            x: Some(to_logical(position.x as f64, scale).round() as i32),
            y: Some(to_logical(position.y as f64, scale).round() as i32),
            width: to_logical(size.width as f64, scale).round() as i32,
            height: to_logical(size.height as f64, scale).round() as i32,
            maximized,
        },
        maximized,
        minimized: false,
    })
}

/// 显示器工作区列表（物理 → 逻辑 DIP，spec D5：[`fit_to_displays`] 相交判定统一
/// 在逻辑空间）。查询失败 → 记日志 + 空表（空表 = 有坐标一律丢弃，保守不跑飞）。
pub fn display_areas<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) -> Vec<DisplayArea> {
    match window.available_monitors() {
        Ok(monitors) => monitors
            .iter()
            .map(|monitor| {
                let work = monitor.work_area();
                DisplayArea {
                    x: work.position.x,
                    y: work.position.y,
                    width: work.size.width as i32,
                    height: work.size.height as i32,
                }
                .to_logical(monitor.scale_factor())
            })
            .collect(),
        Err(err) => {
            eprintln!("shellbench:window:state monitors unavailable: {err}");
            Vec::new()
        }
    }
}

/// 启动事件跟踪（spec D6 接线）：订阅窗口事件 → 锁核心驱动 [`Tracker`]——
/// `Resized`/`Moved` 400ms 防抖、maximize 相对变化与 `CloseRequested` 立即写、
/// `is_minimized()` 守卫全程生效。
///
/// - `restored`：已应用的恢复状态（播种 last-normal，防启动最大化首事件的降级写
///   冲掉坐标）；
/// - `path`：状态文件（应用配置目录 `window-state.json`）。
pub fn track_window_state<W: Window>(window: W, restored: &WindowState, path: &Path) -> StopHandle {
    let writer_path = path.to_path_buf();
    let core = Arc::new_cyclic(|weak: &Weak<Mutex<LiveTracker>>| {
        Mutex::new(Tracker::new(
            SystemClock,
            WakeScheduler { core: weak.clone() },
            restored,
            Box::new(move |state: &WindowState| {
                if let Err(err) = save_state(&writer_path, state) {
                    eprintln!("shellbench:window:state save failed: {err}");
                }
            }),
        ))
    });
    let handler_core = Arc::clone(&core);
    window.subscribe(move |event| {
        handler_core
            .lock()
            .expect("window state tracker 互斥锁中毒")
            .on_event(event);
    });
    StopHandle { core }
}

/// tauri 窗口即接线窗口：`Resized`/`Moved` → [`TrackEvent::Bounds`]、
/// `CloseRequested` → [`TrackEvent::Close`]，样本在事件到达时经 [`sample_of`] 查询。
impl<R: tauri::Runtime> Window for tauri::WebviewWindow<R> {
    fn subscribe<F: Fn(TrackEvent) + Send + 'static>(&self, handler: F) {
        let window = self.clone();
        self.on_window_event(move |event| {
            let tracked = match event {
                tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Moved(_) => {
                    sample_of(&window).map(TrackEvent::Bounds)
                }
                tauri::WindowEvent::CloseRequested { .. } => {
                    sample_of(&window).map(TrackEvent::Close)
                }
                _ => None,
            };
            if let Some(tracked) = tracked {
                handler(tracked);
            }
        });
    }
}

#[cfg(test)]
mod window_state_tests {
    use super::*;

    /// 测试自备的合法 fallback（带坐标——整体回落时必须逐字保留坐标）。
    fn fallback() -> WindowState {
        WindowState {
            x: Some(12),
            y: Some(34),
            width: 1280,
            height: 800,
            maximized: false,
        }
    }

    /// 字段级降级矩阵（语义①）：整体非对象 → fallback 逐字；字段缺失/NaN/Inf →
    /// 回落 fallback；宽高夹 `[960×640 .. 10_000]`、坐标夹 `±20_000`；
    /// `maximized` 严格 `true`；缺一坐标 → 双双省略。
    #[test]
    fn sanitize_field_level_degradation() {
        let fb = fallback();

        // 整体非对象（null / 数组 / 字符串 / 布尔 / 数值——数值分支含 NaN/Inf 语义）
        // → 整体逐字回落（坐标原样保留，不走字段级省略）
        for shape in [
            RawInput::Null,
            RawInput::Array,
            RawInput::Str,
            RawInput::Bool,
            RawInput::Number,
        ] {
            assert_eq!(
                sanitize(&shape, &fb),
                fb,
                "整体非对象必须逐字回落 fallback：{shape:?}"
            );
        }

        // 宽高下限：负宽度 → 960；低于下限的高度 → 640
        let s = sanitize(
            &RawInput::Object(RawFields {
                width: Some(-5.0),
                height: Some(639.0),
                ..RawFields::default()
            }),
            &fb,
        );
        assert_eq!(s.width, 960, "负宽度必须夹到下限 960");
        assert_eq!(s.height, 640, "低于下限的高度必须夹到 640");

        // 宽高上限与 NaN：超上限 → 10_000；NaN → 回落 fallback（非夹紧）
        let s = sanitize(
            &RawInput::Object(RawFields {
                width: Some(10_000.5),
                height: Some(f64::NAN),
                ..RawFields::default()
            }),
            &fb,
        );
        assert_eq!(s.width, 10_000, "超上限宽度必须夹到 10_000");
        assert_eq!(s.height, 800, "NaN 高度必须回落 fallback");

        // Inf 宽高 → 回落 fallback（有限性过滤先于夹紧，绝不夹成 10_000）
        let s = sanitize(
            &RawInput::Object(RawFields {
                width: Some(f64::INFINITY),
                height: Some(f64::NEG_INFINITY),
                ..RawFields::default()
            }),
            &fb,
        );
        assert_eq!(
            (s.width, s.height),
            (1280, 800),
            "Inf 宽高必须回落 fallback 而非夹到上限"
        );

        // 坐标夹紧 ±20_000
        let s = sanitize(
            &RawInput::Object(RawFields {
                x: Some(30_000.0),
                y: Some(-30_000.0),
                ..RawFields::default()
            }),
            &fb,
        );
        assert_eq!(
            (s.x, s.y),
            (Some(20_000), Some(-20_000)),
            "坐标必须夹到 ±20_000"
        );

        // maximized 严格 true：缺失 / Some(false) → false；Some(true) → true
        let s = sanitize(&RawInput::Object(RawFields::default()), &fb);
        assert!(!s.maximized, "maximized 缺失必须为 false（严格 true）");
        let s = sanitize(
            &RawInput::Object(RawFields {
                maximized: Some(false),
                ..RawFields::default()
            }),
            &fb,
        );
        assert!(!s.maximized, "maximized=false 必须保持 false");
        let s = sanitize(
            &RawInput::Object(RawFields {
                maximized: Some(true),
                ..RawFields::default()
            }),
            &fb,
        );
        assert!(s.maximized, "maximized 严格 true 必须恢复最大化");

        // 缺一坐标 → 双双省略（即使 fallback 带坐标——坐标只认输入）
        let s = sanitize(
            &RawInput::Object(RawFields {
                x: Some(100.0),
                ..RawFields::default()
            }),
            &fb,
        );
        assert_eq!((s.x, s.y), (None, None), "缺 y 必须双双省略");
        let s = sanitize(
            &RawInput::Object(RawFields {
                y: Some(100.0),
                ..RawFields::default()
            }),
            &fb,
        );
        assert_eq!((s.x, s.y), (None, None), "缺 x 必须双双省略");

        // 坐标 NaN / Inf → 同缺省（省略，交系统定位）
        let s = sanitize(
            &RawInput::Object(RawFields {
                x: Some(f64::NAN),
                y: Some(100.0),
                ..RawFields::default()
            }),
            &fb,
        );
        assert_eq!((s.x, s.y), (None, None), "NaN 坐标必须省略");
        let s = sanitize(
            &RawInput::Object(RawFields {
                x: Some(f64::NEG_INFINITY),
                y: Some(100.0),
                ..RawFields::default()
            }),
            &fb,
        );
        assert_eq!((s.x, s.y), (None, None), "Inf 坐标必须省略");
    }

    /// 可见性判定（语义②）：与任一工作区相交 → 原样；不相交 → 丢 x/y 留尺寸；
    /// 无坐标 → 不判定原样；边缘相切不算相交。
    #[test]
    fn fit_drops_coords_only_when_invisible() {
        let displays = [
            DisplayArea {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            DisplayArea {
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
            },
        ];

        // 与主屏相交 → 原样
        let on_primary = WindowState {
            x: Some(100),
            y: Some(100),
            width: 1280,
            height: 800,
            maximized: false,
        };
        assert_eq!(
            fit_to_displays(&on_primary, &displays),
            on_primary,
            "与工作区相交必须原样保留"
        );

        // 跨屏压边（x=1800 覆盖主屏右缘）→ 仍相交 → 原样
        let straddle = WindowState {
            x: Some(1800),
            y: Some(500),
            width: 1280,
            height: 800,
            maximized: false,
        };
        assert_eq!(
            fit_to_displays(&straddle, &displays),
            straddle,
            "部分重叠必须原样保留"
        );

        // 与任一工作区都不相交（已拔掉的副屏 x=6000）→ 丢 x/y、留尺寸与 maximized
        let offscreen = WindowState {
            x: Some(6000),
            y: Some(100),
            width: 1280,
            height: 800,
            maximized: true,
        };
        let fitted = fit_to_displays(&offscreen, &displays);
        assert_eq!(
            (fitted.x, fitted.y),
            (None, None),
            "不相交必须丢弃坐标（系统居中）"
        );
        assert_eq!((fitted.width, fitted.height), (1280, 800), "尺寸必须保留");
        assert!(fitted.maximized, "maximized 必须保留");

        // 边缘恰好相切（right == 工作区左缘）不算可见 → 丢
        let touching = WindowState {
            x: Some(-1280),
            y: Some(100),
            width: 1280,
            height: 800,
            maximized: false,
        };
        let fitted = fit_to_displays(&touching, &displays);
        assert_eq!(
            (fitted.x, fitted.y),
            (None, None),
            "边缘相切不算相交（严格不等式）"
        );

        // 无坐标（全缺或缺一）→ 不判定 → 原样（即使工作区列表为空）
        let no_coords = WindowState {
            x: None,
            y: None,
            width: 1280,
            height: 800,
            maximized: false,
        };
        assert_eq!(
            fit_to_displays(&no_coords, &[]),
            no_coords,
            "无坐标必须不判定、原样保留"
        );
        let half = WindowState {
            x: Some(100),
            y: None,
            width: 1280,
            height: 800,
            maximized: false,
        };
        assert_eq!(
            fit_to_displays(&half, &[]),
            half,
            "缺 y 同样不判定、原样保留"
        );

        // 有坐标但工作区列表为空 → 无处可见 → 丢
        let lonely = WindowState {
            x: Some(100),
            y: Some(100),
            width: 1280,
            height: 800,
            maximized: false,
        };
        let fitted = fit_to_displays(&lonely, &[]);
        assert_eq!(
            (fitted.x, fitted.y),
            (None, None),
            "空工作区列表下有坐标必须丢弃"
        );
    }

    /// 坐标换算（语义 D5）：物理 ↔ 逻辑往返零损；125%/100% 混合缩放下
    /// 工作区换算到逻辑空间后相交判定正确（且证明必须换算——物理空间会假阳性）。
    #[test]
    fn logical_physical_conversion_roundtrip() {
        // 往返零损（f64 中间量：125% 等非 2 幂缩放下像素域取整会丢信息，
        // 故换算以 f64 保真、显示层再取整）
        for scale in [1.0, 1.25, 1.5, 2.0, 1.75] {
            for v in [0.0, 1.0, 102.0, 1_000.0, -3_000.0, 20_000.0] {
                let back = to_physical(to_logical(v, scale), scale);
                assert!(
                    (back - v).abs() < 1e-6,
                    "物理→逻辑→物理必须零损：v={v}, scale={scale}, back={back}"
                );
                let back2 = to_logical(to_physical(v, scale), scale);
                assert!(
                    (back2 - v).abs() < 1e-6,
                    "逻辑→物理→逻辑必须零损：v={v}, scale={scale}, back={back2}"
                );
            }
        }

        // 非法 scale（0 / 负 / NaN）→ 原值返回（防御降级，不产生 inf/NaN 坐标）
        assert_eq!(to_logical(100.0, 0.0), 100.0, "scale=0 必须原值返回");
        assert_eq!(to_physical(100.0, -1.0), 100.0, "负 scale 必须原值返回");
        assert_eq!(to_logical(100.0, f64::NAN), 100.0, "NaN scale 必须原值返回");

        // 混合缩放：100% 主屏 + 125% 副屏，物理工作区换算到逻辑 DIP
        let primary = DisplayArea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }
        .to_logical(1.0);
        let secondary = DisplayArea {
            x: 1920,
            y: 0,
            width: 2560,
            height: 1440,
        }
        .to_logical(1.25);
        assert_eq!(
            primary,
            DisplayArea {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080
            },
            "100% 换算必须恒等"
        );
        assert_eq!(
            secondary,
            DisplayArea {
                x: 1536,
                y: 0,
                width: 2048,
                height: 1152
            },
            "125% 副屏必须换算为逻辑 DIP（1920/2560/1440 ÷1.25）"
        );
        let logical_displays = [primary, secondary];

        // 逻辑位置落在 125% 副屏逻辑区 [1536, 3584) 且在主屏逻辑区之外 → 原样
        let on_secondary = WindowState {
            x: Some(2000),
            y: Some(50),
            width: 1280,
            height: 800,
            maximized: false,
        };
        assert_eq!(
            fit_to_displays(&on_secondary, &logical_displays),
            on_secondary,
            "副屏逻辑区内必须原样保留"
        );

        // 逻辑位置 4000：物理空间会被副屏 [1920,4480) 假阳性判可见，
        // 逻辑空间正确判不相交 → 丢坐标（换算防跑飞的判定依据）
        let beyond = WindowState {
            x: Some(4000),
            y: Some(50),
            width: 1280,
            height: 800,
            maximized: false,
        };
        let fitted = fit_to_displays(&beyond, &logical_displays);
        assert_eq!(
            (fitted.x, fitted.y),
            (None, None),
            "逻辑空间判定必须丢弃跑飞坐标（物理空间会假阳性保留）"
        );
        assert_eq!((fitted.width, fitted.height), (1280, 800), "尺寸必须保留");
    }

    /// last-normal 状态机（语义④ + 最小化守卫）：普通态事件更新 last-normal；
    /// 最大化态事件不更新、产出 = last-normal + maximized:true；minimized=true
    /// 事件不更新任何字段（垃圾坐标与 maximize 复位一律忽略）；无 last-normal
    /// 且最大化 → 降级（当前尺寸 + 可观测降级标记）。
    #[test]
    fn last_normal_tracks_only_when_normal() {
        let normal_bounds = WindowState {
            x: Some(100),
            y: Some(50),
            width: 1280,
            height: 800,
            maximized: false,
        };
        let normal = WindowSample {
            bounds: normal_bounds.clone(),
            maximized: false,
            minimized: false,
        };

        // ① 普通态事件 → 更新 last-normal，产出 = 当前 bounds
        let out = track(&TrackState::default(), &normal);
        assert_eq!(
            out.state.last_normal,
            Some(normal_bounds.clone()),
            "普通态事件必须更新 last-normal"
        );
        assert_eq!(
            out.payload,
            Some(normal_bounds.clone()),
            "普通态产出必须等于当前 bounds"
        );
        assert!(!out.degraded, "普通态不置降级标记");

        // ② 最大化态事件 → last-normal 不更新；产出 = last-normal + maximized:true
        let maxed_bounds = WindowState {
            x: Some(0),
            y: Some(0),
            width: 1920,
            height: 1040,
            maximized: true,
        };
        let maxed = WindowSample {
            bounds: maxed_bounds,
            maximized: true,
            minimized: false,
        };
        let out2 = track(&out.state, &maxed);
        assert_eq!(
            out2.state.last_normal,
            Some(normal_bounds.clone()),
            "最大化态事件不得更新 last-normal"
        );
        assert_eq!(
            out2.payload,
            Some(WindowState {
                maximized: true,
                ..normal_bounds.clone()
            }),
            "最大化产出必须 = last-normal + maximized:true"
        );
        assert!(!out2.degraded, "有 last-normal 的最大化不算降级");
        assert!(out2.state.last_maximized, "已知 maximize 态必须记录为 true");

        // ③ 最小化守卫：minimized=true 事件不更新任何字段
        //    （垃圾坐标 + is_maximized 复位的样本必须被整体忽略）
        let minimized = WindowSample {
            bounds: WindowState {
                x: Some(-32_000),
                y: Some(-32_000),
                width: 640,
                height: 480,
                maximized: false,
            },
            maximized: false,
            minimized: true,
        };
        let out3 = track(&out2.state, &minimized);
        assert_eq!(
            out3.state, out2.state,
            "minimized 事件不得更新任何字段（含 last_maximized 不被复位）"
        );
        let guarded = out3.payload.expect("有 last-normal 时守卫期间必须产出载荷");
        assert_eq!(
            (guarded.x, guarded.y),
            (Some(100), Some(50)),
            "守卫载荷必须来自 last-normal，绝无垃圾坐标"
        );
        assert!(guarded.maximized, "守卫载荷必须带最后已知的 maximize 态");

        // ④ 无 last-normal 且最大化 → 降级：当前尺寸 + 可观测降级标记
        let out4 = track(&TrackState::default(), &maxed);
        assert_eq!(
            out4.payload,
            Some(WindowState {
                x: None,
                y: None,
                width: 1920,
                height: 1040,
                maximized: true
            }),
            "降级载荷必须只存当前尺寸（无坐标）"
        );
        assert!(out4.degraded, "无 last-normal 的最大化必须置降级标记");

        // ⑤ 守卫 + 无 last-normal → 无可信载荷（跳过写），状态不变
        let out5 = track(&TrackState::default(), &minimized);
        assert_eq!(out5.state, TrackState::default(), "守卫期间状态必须不变");
        assert!(
            out5.payload.is_none(),
            "无 last-normal 时守卫不得产出载荷（不读垃圾坐标）"
        );
        assert!(!out5.degraded, "守卫跳过不等于降级");
    }

    // ---------- I/O 层（模块 3 Task 2） ----------

    use std::cell::{Cell, RefCell};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// 假时钟（注入 [`Clock`]）：测试直接推进，零真实 sleep。
    struct FakeClock(Rc<Cell<u64>>);

    impl Clock for FakeClock {
        fn now_ms(&self) -> u64 {
            self.0.get()
        }
    }

    /// 假调度（注入 [`Scheduler`]）：只记录登记与撤销，永不自发触发。
    struct FakeScheduler {
        /// 登记过的到期时刻（滑动续期 = 多次登记）。
        arms: Rc<RefCell<Vec<u64>>>,
        /// 撤销次数。
        cancels: Rc<Cell<u32>>,
    }

    impl Scheduler for FakeScheduler {
        fn arm(&mut self, deadline_ms: u64) {
            self.arms.borrow_mut().push(deadline_ms);
        }

        fn cancel(&mut self) {
            self.cancels.set(self.cancels.get() + 1);
        }
    }

    /// 防抖 + 记账 writer 的测试台类型（记账 = `(落盘时刻, 载荷)`）。
    type TestDebounce = Debounce<FakeClock, FakeScheduler, Box<dyn FnMut(&WindowState)>>;

    /// 防抖测试台：外部可推进时钟、读登记与落账（落账 = `(落盘时刻, 载荷)`）。
    struct Harness {
        /// 共享假时钟（推进即注入）。
        tick: Rc<Cell<u64>>,
        /// 登记过的到期时刻。
        arms: Rc<RefCell<Vec<u64>>>,
        /// 撤销次数。
        cancels: Rc<Cell<u32>>,
        /// 落账。
        writes: Rc<RefCell<Vec<(u64, WindowState)>>>,
        /// 被测防抖。
        debounce: TestDebounce,
    }

    /// 构造注入假时钟/假调度/记账 writer 的防抖。
    fn harness() -> Harness {
        let tick = Rc::new(Cell::new(0u64));
        let arms = Rc::new(RefCell::new(Vec::new()));
        let cancels = Rc::new(Cell::new(0u32));
        let writes: Rc<RefCell<Vec<(u64, WindowState)>>> = Rc::new(RefCell::new(Vec::new()));
        let writer_tick = tick.clone();
        let writer_writes = writes.clone();
        let writer: Box<dyn FnMut(&WindowState)> = Box::new(move |state: &WindowState| {
            writer_writes
                .borrow_mut()
                .push((writer_tick.get(), state.clone()));
        });
        let debounce = Debounce::new(
            FakeClock(tick.clone()),
            FakeScheduler {
                arms: arms.clone(),
                cancels: cancels.clone(),
            },
            writer,
        );
        Harness {
            tick,
            arms,
            cancels,
            writes,
            debounce,
        }
    }

    /// pid + 纳秒 nonce 唯一的测试临时目录（防并行冲突，沿仓内探针先例）。
    fn temp_state_dir(tag: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "shellbench-window-state-{tag}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("临时目录必须创建成功");
        dir
    }

    /// 目录条目名（升序）——断言原子写后无临时残留。
    fn dir_entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .expect("目录必须可读")
            .map(|entry| {
                entry
                    .expect("目录项必须可读")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    /// 读兜底分支①：文件不存在 → 默认 `1280×800 / maximized:false`，静默零日志零 panic。
    #[test]
    fn load_missing_file_returns_default_silent() {
        let dir = temp_state_dir("missing");
        let path = dir.join("window-state.json"); // 从未创建
        let expected = WindowState {
            x: None,
            y: None,
            width: 1280,
            height: 800,
            maximized: false,
        };

        let mut warns = 0usize;
        let state = load_state_with(&path, &[], &mut |_: &str| warns += 1);
        assert_eq!(
            state, expected,
            "缺失文件必须回落默认 1280×800/maximized:false"
        );
        assert_eq!(warns, 0, "文件不存在必须静默（不记日志）");

        // 父目录不存在同属 NotFound：同样静默回落
        let absent = dir.join("no-such-dir").join("window-state.json");
        let state = load_state_with(&absent, &[], &mut |_: &str| warns += 1);
        assert_eq!(state, expected, "父目录缺失必须同默认静默");
        assert_eq!(warns, 0, "NotFound 全路径静默");

        // 默认包装（无回调出口）同语义
        assert_eq!(
            load_state(&path, &[]),
            expected,
            "默认包装必须返回同一默认值"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// 读兜底分支②：坏 JSON → 回落默认且记日志（回调可观测）；
    /// 合法但整体非对象 → 整体回落默认且静默（解析成功不算读失败）。
    #[test]
    fn load_corrupt_json_falls_back_with_default() {
        let dir = temp_state_dir("corrupt");
        let path = dir.join("window-state.json");
        let expected = WindowState {
            x: None,
            y: None,
            width: 1280,
            height: 800,
            maximized: false,
        };

        fs::write(&path, b"{not json at all").expect("垃圾字节必须写入");
        let mut warns: Vec<String> = Vec::new();
        let state = load_state_with(&path, &[], &mut |msg: &str| warns.push(msg.to_string()));
        assert_eq!(state, expected, "坏 JSON 必须回落默认");
        assert_eq!(warns.len(), 1, "坏 JSON 必须记日志（可观测）");
        assert!(
            warns[0].contains("parse"),
            "日志位必须指出解析失败：{}",
            warns[0]
        );

        // 空文件（非 JSON）同坏 JSON 分支
        fs::write(&path, b"").expect("空文件必须写入");
        warns.clear();
        let state = load_state_with(&path, &[], &mut |msg: &str| warns.push(msg.to_string()));
        assert_eq!(state, expected, "空文件必须回落默认");
        assert_eq!(warns.len(), 1, "空文件必须记日志");

        // 合法 JSON 但整体非对象（null/布尔/数值/字符串/数组）→ 整体回落默认且静默
        for text in [
            b"null".as_slice(),
            b"true".as_slice(),
            b"42".as_slice(),
            b"\"str\"".as_slice(),
            b"[1,2,3]".as_slice(),
        ] {
            fs::write(&path, text).expect("合法非对象 JSON 必须写入");
            warns.clear();
            let state = load_state_with(&path, &[], &mut |msg: &str| warns.push(msg.to_string()));
            assert_eq!(
                state,
                expected,
                "非对象 JSON 必须整体回落默认：{}",
                String::from_utf8_lossy(text)
            );
            assert!(
                warns.is_empty(),
                "解析成功的非对象不记日志：{}",
                String::from_utf8_lossy(text)
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// 读兜底分支③：超界/负值/非数值字段 → 夹紧到 D4 区间（夹后可见则坐标保留）。
    #[test]
    fn load_out_of_bounds_fields_clamped() {
        let dir = temp_state_dir("bounds");
        let path = dir.join("window-state.json");
        // 覆盖夹紧后矩形 (20000,-20000,960,10000) 的工作区（保证夹紧结果不被防跨屏丢弃）
        let displays = [DisplayArea {
            x: -25_000,
            y: -25_000,
            width: 60_000,
            height: 60_000,
        }];

        fs::write(
            &path,
            br#"{"x":30000,"y":-40000,"width":500,"height":99999,"maximized":"yes"}"#,
        )
        .expect("越界文件必须写入");
        let mut warns = 0usize;
        let state = load_state_with(&path, &displays, &mut |_: &str| warns += 1);
        assert_eq!(
            (state.x, state.y),
            (Some(20_000), Some(-20_000)),
            "坐标必须夹到 ±20_000"
        );
        assert_eq!(state.width, 960, "低于下限的宽度必须夹到 960");
        assert_eq!(state.height, 10_000, "超上限的高度必须夹到 10_000");
        assert!(!state.maximized, "非布尔 maximized 必须归一为 false");
        assert_eq!(warns, 0, "读取成功只夹紧、不记日志");

        // 负宽 + 低于下限的高 → 双下限；缺坐标 → 省略
        fs::write(&path, br#"{"width":-10,"height":100}"#).expect("负值文件必须写入");
        let state = load_state_with(&path, &[], &mut |_: &str| warns += 1);
        assert_eq!(
            (state.width, state.height),
            (960, 640),
            "负宽/低高必须夹到下限 960×640"
        );
        assert_eq!((state.x, state.y), (None, None), "缺坐标必须省略");
        assert_eq!(warns, 0, "夹紧路径零日志");
        let _ = fs::remove_dir_all(&dir);
    }

    /// 原子写 + 往返（D4⑤）：`create_new` 临时文件 + rename；读后目录仅目标文件（无 tmp 残留）；
    /// 坐标缺省省略字段；覆盖写可用；读回逐字段相等。
    #[test]
    fn save_is_atomic_and_roundtrips() {
        let dir = temp_state_dir("save");
        let path = dir.join("window-state.json");
        let displays = [DisplayArea {
            x: -100,
            y: -100,
            width: 4_000,
            height: 4_000,
        }];

        let full = WindowState {
            x: Some(10),
            y: Some(20),
            width: 1_000,
            height: 700,
            maximized: true,
        };
        save_state(&path, &full).expect("首次保存必须成功");
        assert_eq!(
            dir_entries(&dir),
            vec!["window-state.json".to_string()],
            "原子写后目录必须只有目标文件（无 tmp 残留）"
        );
        let text = fs::read_to_string(&path).expect("目标文件必须可读");
        assert!(text.contains("\"x\":10"), "坐标 x 必须写入：{text}");
        assert!(text.contains("\"y\":20"), "坐标 y 必须写入：{text}");
        assert!(
            text.contains("\"maximized\":true"),
            "maximized 必须写入：{text}"
        );
        assert_eq!(load_state(&path, &displays), full, "写后读回必须逐字段相等");

        // 覆盖写（rename 替换既有文件）+ 缺坐标省略字段
        let bare = WindowState {
            x: None,
            y: None,
            width: 1280,
            height: 800,
            maximized: false,
        };
        save_state(&path, &bare).expect("覆盖保存必须成功");
        assert_eq!(
            dir_entries(&dir),
            vec!["window-state.json".to_string()],
            "覆盖写同样不留 tmp 残留"
        );
        let text = fs::read_to_string(&path).expect("目标文件必须可读");
        assert!(!text.contains("\"x\""), "缺 x 必须省略字段：{text}");
        assert!(!text.contains("\"y\""), "缺 y 必须省略字段：{text}");
        assert_eq!(
            load_state(&path, &displays),
            bare,
            "覆盖写后读回必须逐字段相等"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// 防抖合并（D4③，注入时钟/调度、零真实 sleep）：10 连发 → 只在末次事件 +400ms 落一次。
    #[test]
    fn debounce_merges_bursts_within_400ms() {
        let mut h = harness();
        let payload = WindowState {
            x: Some(1),
            y: Some(2),
            width: 1280,
            height: 800,
            maximized: false,
        };

        for i in 0..10u64 {
            h.tick.set(i * 10);
            h.debounce.schedule(&payload);
            assert!(
                !h.debounce.due(),
                "窗口内（事件 +400ms 前）不得落盘：t={}",
                h.tick.get()
            );
        }
        assert_eq!(
            h.arms.borrow().len(),
            10,
            "每次事件必须重新登记唤醒（滑动续期）"
        );
        assert_eq!(
            *h.arms.borrow().last().expect("必须登记过唤醒"),
            490,
            "末次事件 t=90 的到期时刻必须 = 90+400"
        );
        assert!(h.debounce.is_pending(), "合并期间必须保持 pending");

        h.tick.set(489);
        assert!(!h.debounce.due(), "t=489（到期前）不得落盘");
        h.tick.set(490);
        assert!(h.debounce.due(), "恰好末次事件 +400ms 必须落盘");
        h.tick.set(2_000);
        assert!(!h.debounce.due(), "落盘后不得再落（合并为一次）");

        let recorded = h.writes.borrow().clone();
        assert_eq!(recorded.len(), 1, "10 连发必须只落一次");
        assert_eq!(recorded[0].0, 490, "落盘时刻必须 = 末次事件 +400ms");
        assert_eq!(recorded[0].1, payload, "落盘载荷必须为末次事件载荷");
        assert_eq!(h.cancels.get(), 0, "合并期间不得走取消路径");
        assert!(!h.debounce.is_pending(), "落盘后 pending 必须清空");
    }

    /// 立即写绕过防抖（Focus 4）：pending 中立即写 → 终态落盘一次 + pending 唤醒取消
    /// （此后任何时刻都不再有第二次写）。
    #[test]
    fn immediate_persist_bypasses_debounce() {
        let mut h = harness();
        let stale = WindowState {
            x: Some(1),
            y: Some(2),
            width: 1280,
            height: 800,
            maximized: false,
        };
        let final_state = WindowState {
            x: None,
            y: None,
            width: 1_920,
            height: 1_040,
            maximized: true,
        };

        h.tick.set(0);
        h.debounce.schedule(&stale);
        assert!(h.debounce.is_pending(), "调度后必须 pending");
        assert_eq!(h.arms.borrow().len(), 1, "已登记到期唤醒");

        h.tick.set(100);
        let had_pending = h.debounce.persist_now(&final_state);
        assert!(had_pending, "立即写必须取消 pending 唤醒");
        assert!(!h.debounce.is_pending(), "立即写后不得残留 pending");
        assert_eq!(h.cancels.get(), 1, "pending 唤醒必须被撤销一次");

        h.tick.set(400);
        assert!(!h.debounce.due(), "被取消的唤醒不得再触发");
        h.tick.set(10_000);
        assert!(!h.debounce.due(), "任何时刻都不得出现第二次写");
        assert_eq!(h.arms.borrow().len(), 1, "立即写不得再登记新的唤醒");

        let recorded = h.writes.borrow().clone();
        assert_eq!(recorded.len(), 1, "必须恰好一次写（无双写）");
        assert_eq!(recorded[0].0, 100, "落盘时刻必须是立即写时刻");
        assert_eq!(
            recorded[0].1, final_state,
            "落盘载荷必须是终态而非 pending 旧载荷"
        );
    }

    /// stop 取消 pending（不落盘）：登记后 stop → 唤醒撤销、到期永不落盘。
    #[test]
    fn debounce_timer_cancelled_on_stop() {
        let mut h = harness();
        let payload = WindowState {
            x: Some(3),
            y: Some(4),
            width: 1280,
            height: 800,
            maximized: false,
        };

        h.tick.set(0);
        h.debounce.schedule(&payload);
        assert!(h.debounce.is_pending(), "调度后必须 pending");

        h.tick.set(50);
        assert!(h.debounce.stop(), "stop 必须报告取消了 pending");
        assert_eq!(h.cancels.get(), 1, "pending 唤醒必须被撤销");
        assert!(!h.debounce.is_pending(), "stop 后不得残留 pending");
        assert!(!h.debounce.stop(), "重复 stop 不得重复计撤销");

        h.tick.set(400);
        assert!(!h.debounce.due(), "被取消的唤醒不得再触发");
        h.tick.set(10_000);
        assert!(!h.debounce.due(), "stop 后任何时刻都不得落盘");
        assert!(h.writes.borrow().is_empty(), "stop 取消不得落盘（无写）");
    }

    /// 最小化守卫落盘（Focus 2）：minimized 期间到期写 → 载荷 = last-normal + 已知
    /// maximize 态，绝无垃圾坐标（`-32000` 不得进文件）。
    #[test]
    fn persist_uses_last_normal_while_minimized() {
        let dir = temp_state_dir("minimized");
        let path = dir.join("window-state.json");
        let tick = Rc::new(Cell::new(0u64));
        let writer_path = path.clone();
        let mut debounce = Debounce::new(
            FakeClock(tick.clone()),
            FakeScheduler {
                arms: Rc::new(RefCell::new(Vec::new())),
                cancels: Rc::new(Cell::new(0)),
            },
            Box::new(move |state: &WindowState| {
                save_state(&writer_path, state).expect("到期写必须成功");
            }),
        );

        let normal = WindowState {
            x: Some(100),
            y: Some(50),
            width: 1280,
            height: 800,
            maximized: false,
        };
        let track_state = TrackState::default();

        // t=0：普通态事件 → 记录 last-normal + 调度
        tick.set(0);
        let out = track(
            &track_state,
            &WindowSample {
                bounds: normal.clone(),
                maximized: false,
                minimized: false,
            },
        );
        let track_state = out.state;
        debounce.schedule(&out.payload.expect("普通态事件必有载荷"));

        // t=10：最大化事件 → last-maximized=true，载荷 = last-normal + maximized:true
        tick.set(10);
        let out = track(
            &track_state,
            &WindowSample {
                bounds: WindowState {
                    x: None,
                    y: None,
                    width: 1920,
                    height: 1040,
                    maximized: true,
                },
                maximized: true,
                minimized: false,
            },
        );
        assert_eq!(
            out.state.last_normal,
            Some(normal),
            "最大化事件不得更新 last-normal"
        );
        let track_state = out.state;
        debounce.schedule(&out.payload.expect("最大化事件必有载荷"));

        // t=20：最小化事件（垃圾坐标 -32000 + maximize 复位）→ 守卫整体忽略
        tick.set(20);
        let out = track(
            &track_state,
            &WindowSample {
                bounds: WindowState {
                    x: Some(-32_000),
                    y: Some(-32_000),
                    width: 640,
                    height: 480,
                    maximized: false,
                },
                maximized: false,
                minimized: true,
            },
        );
        assert_eq!(
            out.state, track_state,
            "守卫期间状态不得更新（含 last_maximized 不复位）"
        );
        let guarded = out.payload.expect("有 last-normal 时守卫必有载荷");
        assert_eq!(
            (guarded.x, guarded.y),
            (Some(100), Some(50)),
            "守卫载荷必须来自 last-normal"
        );
        debounce.schedule(&guarded);

        // 到期（末次事件 t=20 + 400ms）→ 落盘守卫载荷
        tick.set(419);
        assert!(!debounce.due(), "到期前不得落盘");
        tick.set(420);
        assert!(debounce.due(), "防抖必须在末次事件 +400ms 到期落盘");

        let text = fs::read_to_string(&path).expect("落盘文件必须可读");
        assert!(!text.contains("-32000"), "文件绝无垃圾坐标：{text}");
        assert!(
            text.contains("\"x\":100") && text.contains("\"y\":50"),
            "文件必须写 last-normal 坐标：{text}"
        );
        assert!(
            text.contains("\"maximized\":true"),
            "文件必须带最后已知 maximize 态：{text}"
        );

        let displays = [DisplayArea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }];
        assert_eq!(
            load_state(&path, &displays),
            guarded,
            "读回必须等于守卫载荷"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ---------- 接线层（模块 3 Task 3） ----------

    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use tauri::test::{mock_builder, mock_context, noop_assets};

    /// 假窗口 handler 形态（`type_complexity` 防线）：由测试代投事件。
    type FakeHandler = Box<dyn Fn(TrackEvent) + Send>;

    /// 假窗口（接线注入）：`subscribe` 注册的 handler 由测试代投——mock 不承载窗口
    /// 事件（见 [`mock_runtime_window_carrier_probe`]），事件序列全由本假窗口供给。
    #[derive(Clone, Default)]
    struct FakeWindow {
        /// 单槽 handler（接线只注册一次）。
        handler: Arc<Mutex<Option<FakeHandler>>>,
    }

    impl Window for FakeWindow {
        fn subscribe<F: Fn(TrackEvent) + Send + 'static>(&self, handler: F) {
            *self.handler.lock().expect("假窗口 handler 锁中毒") = Some(Box::new(handler));
        }
    }

    impl FakeWindow {
        /// 代投一次事件（等价 tauri 向 listener 投递）。
        fn fire(&self, event: TrackEvent) {
            let guard = self.handler.lock().expect("假窗口 handler 锁中毒");
            let handler = guard.as_ref().expect("handler 必须先经 subscribe 注册");
            handler(event);
        }
    }

    /// 接线顺序（Focus 1）：编排函数严格 `load → apply（position/size/maximize）→ reveal`；
    /// reveal 回调执行时 apply 必已发生——恢复发生在揭示三路触发之前，用户永不见窗口跳变。
    #[test]
    fn state_applied_before_reveal_trigger() {
        let order = Rc::new(RefCell::new(Vec::<&'static str>::new()));
        let applied = Rc::new(RefCell::new(None::<WindowState>));
        let loaded = WindowState {
            x: Some(11),
            y: Some(22),
            width: 1_000,
            height: 700,
            maximized: true,
        };

        let order_load = Rc::clone(&order);
        let loaded_inject = loaded.clone();
        let order_apply = Rc::clone(&order);
        let applied_inject = Rc::clone(&applied);
        let order_reveal = Rc::clone(&order);
        let applied_check = Rc::clone(&applied);
        let loaded_check = loaded.clone();

        let returned = restore_then_reveal(
            move || {
                order_load.borrow_mut().push("load");
                loaded_inject
            },
            move |state: &WindowState| {
                order_apply.borrow_mut().push("apply");
                *applied_inject.borrow_mut() = Some(state.clone());
            },
            move || {
                // reveal 触点（Focus 1 断言点）：此刻 apply 必已发生
                assert_eq!(
                    *applied_check.borrow(),
                    Some(loaded_check.clone()),
                    "reveal 触发时 apply 必须已发生（恢复先于揭示）"
                );
                order_reveal.borrow_mut().push("reveal");
            },
        );

        assert_eq!(
            *order.borrow(),
            ["load", "apply", "reveal"],
            "严格序必须 load → apply → reveal"
        );
        assert_eq!(returned, loaded, "编排必须返回已应用状态（跟踪层播种用）");
    }

    /// 事件跟踪全链（Focus 2/3/4 + 硬交接①）：以注入事件序列驱动 tracker——
    /// Resized 连发 → 400ms 恰落一次；maximize 相对变化 → 立即写；minimized 期间
    /// 载荷守卫（垃圾坐标绝不落盘）；CloseRequested → 同步立即终态写（取消 pending
    /// 防双写）；守卫期且无 last-normal → 跳过不写。
    #[test]
    fn debounced_save_and_immediate_close_write_through_tracker() {
        let dir = temp_state_dir("tracker");
        let path = dir.join("window-state.json");
        let tick = Rc::new(Cell::new(0u64));
        let arms = Rc::new(RefCell::new(Vec::<u64>::new()));
        let cancels = Rc::new(Cell::new(0u32));
        let writes = Arc::new(Mutex::new(Vec::<WindowState>::new()));

        let writer_path = path.clone();
        let writer_writes = Arc::clone(&writes);
        let mut tracker = Tracker::new(
            FakeClock(Rc::clone(&tick)),
            FakeScheduler {
                arms: Rc::clone(&arms),
                cancels: Rc::clone(&cancels),
            },
            &WindowState {
                x: Some(100),
                y: Some(50),
                width: 1280,
                height: 800,
                maximized: false,
            },
            Box::new(move |state: &WindowState| {
                writer_writes
                    .lock()
                    .expect("写账锁中毒")
                    .push(state.clone());
                save_state(&writer_path, state).expect("落盘必须成功");
            }),
        );

        let normal = |x: i32| WindowSample {
            bounds: WindowState {
                x: Some(x),
                y: Some(50),
                width: 1280,
                height: 800,
                maximized: false,
            },
            maximized: false,
            minimized: false,
        };
        let minimized_garbage = WindowSample {
            bounds: WindowState {
                x: Some(-32_000),
                y: Some(-32_000),
                width: 640,
                height: 480,
                maximized: false,
            },
            maximized: false,
            minimized: true,
        };

        // 阶段① Resized 连发 → 滑动合并，末次事件 +400ms 恰落一次
        for i in 0..10u64 {
            tick.set(i * 10);
            tracker.on_event(TrackEvent::Bounds(normal(100 + i as i32)));
            assert!(!tracker.due(), "窗口内不得落盘：t={}", tick.get());
        }
        assert_eq!(arms.borrow().len(), 10, "每次事件必须重新登记唤醒");
        assert_eq!(
            *arms.borrow().last().expect("必须登记过唤醒"),
            490,
            "末次事件 t=90 的到期时刻必须 = 90+400"
        );
        tick.set(489);
        assert!(!tracker.due(), "到期前不得落盘");
        tick.set(490);
        assert!(tracker.due(), "末次事件 +400ms 必须落盘");
        {
            let recorded = writes.lock().expect("写账锁中毒").clone();
            assert_eq!(recorded.len(), 1, "连发必须只落一次");
            assert_eq!(
                (recorded[0].x, recorded[0].y),
                (Some(109), Some(50)),
                "载荷必须为末次事件 bounds"
            );
            assert!(!recorded[0].maximized, "普通态载荷必须 maximized=false");
        }

        // 阶段② maximize 相对变化 → 立即写（D6 推导触发源）
        tick.set(500);
        tracker.on_event(TrackEvent::Bounds(WindowSample {
            bounds: WindowState {
                x: None,
                y: None,
                width: 1920,
                height: 1040,
                maximized: true,
            },
            maximized: true,
            minimized: false,
        }));
        {
            let recorded = writes.lock().expect("写账锁中毒").clone();
            assert_eq!(recorded.len(), 2, "maximize 相对变化必须立即写");
            assert_eq!(
                (recorded[1].x, recorded[1].y),
                (Some(109), Some(50)),
                "最大化载荷必须 = last-normal 坐标（normal bounds 自维护）"
            );
            assert!(recorded[1].maximized, "载荷必须 maximized=true");
        }
        tick.set(900);
        assert!(!tracker.due(), "立即写后不得再出现落盘");
        assert_eq!(writes.lock().expect("写账锁中毒").len(), 2, "不得双写");

        // 阶段③ minimized 守卫：垃圾坐标整体忽略，载荷 = last-normal + 已知 maximize 态
        tick.set(1000);
        tracker.on_event(TrackEvent::Bounds(minimized_garbage.clone()));
        assert!(tracker.is_pending(), "守卫载荷必须进入防抖（到期写路径）");

        // 阶段④ CloseRequested → 同步立即终态写（取消 pending 防双写）
        tick.set(1010);
        tracker.on_event(TrackEvent::Close(minimized_garbage.clone()));
        assert_eq!(cancels.get(), 1, "立即写必须取消 pending 唤醒");
        {
            let recorded = writes.lock().expect("写账锁中毒").clone();
            assert_eq!(recorded.len(), 3, "Close 必须同步立即写（终态恰一次）");
            let last = recorded.last().expect("必须有第三次写");
            assert_eq!(
                (last.x, last.y),
                (Some(109), Some(50)),
                "Close 载荷必须来自 last-normal，绝无垃圾坐标"
            );
            assert!(last.maximized, "Close 载荷必须带最后已知 maximize 态");
        }
        tick.set(2000);
        assert!(!tracker.due(), "被取消的唤醒不得再落盘");
        assert_eq!(
            writes.lock().expect("写账锁中毒").len(),
            3,
            "不得出现第四次写"
        );
        let text = fs::read_to_string(&path).expect("落盘文件必须可读");
        assert!(!text.contains("-32000"), "文件绝无垃圾坐标：{text}");

        // 阶段⑤ 硬交接①：守卫期 + 无 last-normal → payload=None → 跳过不写
        let fresh_path = dir.join("fresh.json");
        let mut fresh = Tracker::new(
            FakeClock(Rc::clone(&tick)),
            FakeScheduler {
                arms: Rc::new(RefCell::new(Vec::new())),
                cancels: Rc::new(Cell::new(0)),
            },
            &WindowState {
                x: None,
                y: None,
                width: 1280,
                height: 800,
                maximized: false,
            },
            Box::new({
                let fresh_path = fresh_path.clone();
                move |state: &WindowState| {
                    save_state(&fresh_path, state).expect("落盘必须成功");
                }
            }),
        );
        fresh.track.last_normal = None; // 注入「无 last-normal」前提（种子后的防御路径）
        fresh.on_event(TrackEvent::Close(minimized_garbage));
        assert!(
            !fresh_path.exists(),
            "无 last-normal 的 Close 必须跳过不写（绝不拿垃圾数据写盘，硬交接①）"
        );
        assert!(!fresh.is_pending(), "跳过写不得留下 pending 唤醒");

        let _ = fs::remove_dir_all(&dir);
    }

    /// 接线胶水（`track_window_state` 真函数路径）：假窗口 + 生产调度——Close 事件经
    /// subscribe 注册的 handler 同步落盘；`stop()` 后事件一律 no-op。
    #[test]
    fn track_window_state_wires_window_events_to_disk() {
        let dir = temp_state_dir("glue");
        let path = dir.join("window-state.json");
        let fake = FakeWindow::default();
        let restored = WindowState {
            x: Some(7),
            y: Some(8),
            width: 1280,
            height: 800,
            maximized: false,
        };
        let handle = track_window_state(fake.clone(), &restored, &path);

        // Close 事件（同步立即写路径）经 subscribe 注册的 handler 落盘
        fake.fire(TrackEvent::Close(WindowSample {
            bounds: WindowState {
                x: Some(300),
                y: Some(400),
                width: 1_000,
                height: 700,
                maximized: false,
            },
            maximized: false,
            minimized: false,
        }));
        let first = fs::read_to_string(&path).expect("Close 必须同步落盘");
        assert!(
            first.contains("\"x\":300") && first.contains("\"y\":400"),
            "落盘载荷必须来自事件样本：{first}"
        );

        // stop() 后事件一律 no-op
        handle.stop();
        fake.fire(TrackEvent::Close(WindowSample {
            bounds: WindowState {
                x: Some(999),
                y: Some(999),
                width: 960,
                height: 640,
                maximized: false,
            },
            maximized: false,
            minimized: false,
        }));
        assert_eq!(
            fs::read_to_string(&path).expect("文件必须仍在"),
            first,
            "stop 之后不得再落盘"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// mock 承载探测（spec R3 逃生口裁定器）：实测 `tauri::test` mock 窗口对
    /// ①事件投递 ②set_position/set_size/maximize 生效观测 ③显示器列表 的承载性——
    /// 不承载即回滚该层自动化、语义移交真机清单（结论入任务报告）。
    #[test]
    fn mock_runtime_window_carrier_probe() {
        let app = mock_builder()
            .build(mock_context(noop_assets()))
            .expect("mock app 构建成功");
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock 窗口创建成功");

        // 探测① 事件投递：注册 handler 后执行真机必发事件的操作
        // （restore → set_position/set_size/maximize），观察是否有任何事件到达
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_inject = Arc::clone(&hits);
        window.subscribe(move |_| {
            hits_inject.fetch_add(1, Ordering::SeqCst);
        });
        restore_state(
            &window,
            &WindowState {
                x: Some(100),
                y: Some(100),
                width: 1000,
                height: 700,
                maximized: true,
            },
        );
        // 给潜在的异步投递留一个窗口（mock 无事件循环，实测恒 0）
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(
            hits.load(Ordering::SeqCst),
            0,
            "mock 不投递窗口事件（实测）→ 事件语义移交真机清单（R3 逃生口）"
        );

        // 探测② set_position/set_size/maximize 生效观测：mock 恒 (0,0)/0/false
        let sample = sample_of(&window).expect("mock 样本查询必须可用");
        assert_eq!(
            (sample.bounds.x, sample.bounds.y),
            (Some(0), Some(0)),
            "mock set_position 为 no-op（实测）→ 位置恢复不可在 mock 上验证"
        );
        assert_eq!(
            (sample.bounds.width, sample.bounds.height),
            (0, 0),
            "mock outer_size 恒 0（实测）→ 尺寸恢复不可在 mock 上验证"
        );
        assert!(
            !sample.maximized,
            "mock maximize 为 no-op（实测）→ 最大化恢复不可在 mock 上验证"
        );
        assert!(!sample.minimized, "mock is_minimized 恒 false（实测）");

        // 探测③ 显示器列表：mock 恒空 → fit_to_displays 防跑飞不可在 mock 上验证
        assert!(
            display_areas(&window).is_empty(),
            "mock available_monitors 恒空（实测）→ 防跨屏判定移交真机清单"
        );
    }
}
