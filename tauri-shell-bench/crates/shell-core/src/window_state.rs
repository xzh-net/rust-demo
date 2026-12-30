//! 窗口状态持久化纯函数核心（模块 3 Task 1）。
//!
//! 四块纯逻辑，全部零 tauri 依赖、纯数据进出（I/O 与接线由后续任务承载）：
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
//! 常数逐字：下限 `960×640`、上限 `10_000`、坐标夹 `±20_000`
//! （`400ms` 防抖属 I/O 层调度，不在本层）。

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
}
