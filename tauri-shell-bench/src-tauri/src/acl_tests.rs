//! ACL 运行时负向验证（Task 9，spec §4 #6 五断言 + #1b 运行时层）——安全验收最终关口。
//!
//! **上下文铁律（Spike-2 陷阱，逐字照办）**：全部测试用 `mock_builder()` +
//! **`generate_context!("tauri.conf.json")`**（真实 ACL 解析）。**禁用 `mock_context(noop)`**——
//! Spike-2 实测 noop 上下文的 ACL 解析结果恒空（`Resolved::default()`），**空 ACL =
//! default-allow（全放行）**；用错上下文会让「未授权被拒」断言假绿（spec §6 回填第 1 条、
//! 计划 §mock 上下文陷阱钉子）。
//!
//! 五断言（spec §4 #6）+ #1b：
//! ① `authorized_window_invokes_successfully`——授权窗口 `main` 调用成功；
//! ② `unauthorized_window_is_rejected`——未授权窗口 `other` 调用被拒；
//! ③ `rejection_is_acl_not_notfound`——拒绝确来自 ACL：窗口形态特征 `not allowed on window`
//!    与授权引用 `allow-demo-ping` 同时命中，且不含 `Command not found`（未注册特征）；
//! ④ `rejection_payload_matches_frontend_fixture`——实测窗口形态串与 Spike-2 全局形态串
//!    分别喂 spec §2.2 规则，**两形态映射都锁**为 `SHELL_UNAUTHORIZED`（窗口形态串与
//!    `src/lib/errors.test.ts` fixture 逐字同源，Task 9 实测捕获、spec §2.2 v0.6 回填）；
//! ⑤ `tests_are_repeatable`——**不写 `#[test]`**（preflight 裁定）：可重复性以 Step 4 双跑为证
//!    （`cargo test -- --test-threads=1` 与默认线程各一次均绿）。本文件测试各自建 app/window、
//!    无共享全局状态，顺序与线程无关。
//! #1b `fail_command_rejects_with_four_field_dto`——`demo_ping(fail:true)` 真实 reject 载荷
//!     内层恰为四字段 DTO（B6：外层形态未实测，若为字符串先解析；内层断言不弱化）。
//! ⑥（模块 2 T5，spec D4）`window_command_unauthorized_window_is_rejected`——窗口域壳命令
//!     `window_is_maximized` 在未授权窗口 `other` 上被 ACL 拒绝（窗口形态特征 + 授权引用
//!     `allow-window-is-maximized` 命中，且非 `Command not found` = 注册面完好）。

use std::collections::BTreeSet;

use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{get_ipc_response, mock_builder, INVOKE_KEY};
use tauri::webview::InvokeRequest;

type MockApp = tauri::App<tauri::test::MockRuntime>;
type MockWindow = tauri::WebviewWindow<tauri::test::MockRuntime>;

/// mock app + 授权窗口 `main`（capability `windows = ["main"]`）。
/// invoke 注册面复用唯一收集点 `crate::specta_builder`（与 probes.rs 同款配方）。
fn app_with_main_window() -> (MockApp, MockWindow) {
    let app = mock_builder()
        .invoke_handler(crate::specta_builder().invoke_handler())
        .build(tauri::generate_context!("tauri.conf.json"))
        .expect(
            "mock app 构建失败（必须 generate_context! 真实 ACL 上下文，见文件头 Spike-2 陷阱）",
        );
    let main = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("main 窗口创建失败（label 必须为 main，capability windows = [\"main\"]）");
    (app, main)
}

/// 同 app 再建未授权窗口 `other`（label 不在 capability `windows = ["main"]` 内）。
fn other_window(app: &MockApp) -> MockWindow {
    tauri::WebviewWindowBuilder::new(app, "other", Default::default())
        .build()
        .expect("other 窗口创建失败")
}

/// 逐命令 mock invoke 请求（url 按本地 IPC 形态区分平台，与 probes.rs / tauri::test 文档一致）。
fn invoke_request(cmd: &str, args: serde_json::Value) -> InvokeRequest {
    InvokeRequest {
        cmd: cmd.to_string(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: if cfg!(any(windows, target_os = "android")) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        }
        .parse()
        .expect("IPC url 解析失败"),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    }
}

/// 取回被拒 invoke 的原始 reject 载荷（`Err(serde_json::Value)`）。
/// 框架拒绝（ACL/未注册）与业务 reject 均落在 `Err` 侧；返回 `Ok` 即断言前提不成立。
fn reject_payload(window: &MockWindow, cmd: &str, args: serde_json::Value) -> serde_json::Value {
    get_ipc_response(window, invoke_request(cmd, args))
        .expect_err("本次 invoke 必须被拒（返回 Ok 即断言前提不成立）")
}

/// reject 载荷的原始文本（断言③④的「错误串」）：Spike-2 实测框架拒绝外层为 JSON 字符串，
/// 即原始拒绝文本本身；若外层为对象（B6：外层形态未实测）则退回其 JSON 文本。
fn reject_text(window: &MockWindow, cmd: &str, args: serde_json::Value) -> String {
    let payload = reject_payload(window, cmd, args);
    match payload.as_str() {
        Some(s) => s.to_string(),
        None => payload.to_string(),
    }
}

/// spec §2.2 归一化匹配规则的 Rust 等价实现（与 `src/lib/errors.ts` `normalizeError` 同规则）。
/// ⚠️ 两种框架拒绝共享 `not allowed` 前缀（Spike-2 实测），必须按**特征段**区分
/// （`Permissions associated with this command` = Spike-2 全局形态；`not allowed on window` =
/// Task 9 窗口形态实测回填；`Command not found` = 未注册）——禁只匹配 `not allowed`
/// （spec §2.2 警告）。
fn normalized_code(text: &str) -> &'static str {
    const ACL_MARKER: &str = "Permissions associated with this command";
    const ACL_WINDOW_MARKER: &str = "not allowed on window";
    const NOT_FOUND_MARKER: &str = "Command not found";
    if text.contains(ACL_MARKER) || text.contains(ACL_WINDOW_MARKER) {
        "SHELL_UNAUTHORIZED"
    } else if text.contains(NOT_FOUND_MARKER) {
        "SHELL_COMMAND_NOT_FOUND"
    } else {
        "SHELL_UNKNOWN"
    }
}

/// 断言①：授权窗口 `main` invoke `demo_ping(echo:"hi")` → `Ok` 且 `pong == "hi"`（命令真被执行）。
#[test]
fn authorized_window_invokes_successfully() {
    let (_app, main) = app_with_main_window();
    let res = get_ipc_response(
        &main,
        invoke_request("demo_ping", serde_json::json!({"echo": "hi", "fail": null})),
    );
    let body = res.unwrap_or_else(|err| {
        panic!("授权窗口 main invoke demo_ping 必须成功（capability windows=[\"main\"] 已授权）：{err}")
    });
    let payload: serde_json::Value = body
        .deserialize()
        .unwrap_or_else(|e| panic!("demo_ping 响应体不是 JSON：{e}"));
    assert_eq!(
        payload["pong"], "hi",
        "授权窗口调用应真实执行并回显 echo：{payload}"
    );
}

/// 断言②：同 app 再建 label `other` 的 `WebviewWindow` → invoke `demo_ping` → `Err`
/// （`other` 不在 capability `windows = ["main"]` 内，必须被 ACL 拒绝）。
#[test]
fn unauthorized_window_is_rejected() {
    let (app, _main) = app_with_main_window();
    let other = other_window(&app);
    let res = get_ipc_response(
        &other,
        invoke_request("demo_ping", serde_json::json!({"echo": "hi", "fail": null})),
    );
    assert!(
        res.is_err(),
        "未授权窗口 other invoke demo_ping 必须被拒（capability windows=[\"main\"] 不含 other）：got Ok({:?})",
        res.ok()
    );
}

/// 断言③：② 的错误串确来自 ACL——**含** 窗口形态特征 `not allowed on window` 且**含**
/// `allow-demo-ping`（capability 授权引用），且**不含** `Command not found`
/// （未注册特征，= generate_handler! 未覆盖，属另一类故障）。
#[test]
fn rejection_is_acl_not_notfound() {
    let (app, _main) = app_with_main_window();
    let other = other_window(&app);
    let raw = reject_text(
        &other,
        "demo_ping",
        serde_json::json!({"echo": "hi", "fail": null}),
    );
    assert!(
        raw.contains("not allowed on window"),
        "拒绝串必须含窗口形态 ACL 特征（Task 9 实测形状，spec §2.2 v0.6 回填）：{raw}"
    );
    assert!(
        raw.contains("allow-demo-ping"),
        "拒绝串必须含被拒命令的授权引用（capability: default, permission: allow-demo-ping）：{raw}"
    );
    assert!(
        !raw.contains("Command not found"),
        "拒绝串不得含未注册特征（否则是 generate_handler! 断裂而非 ACL 拒绝）：{raw}"
    );
}

/// 断言④（Rust 侧对齐，**两形态映射都锁**）：实测窗口形态串与 Spike-2 全局形态串分别喂
/// spec §2.2 匹配规则，必须都归一化为 `SHELL_UNAUTHORIZED`。窗口形态串与
/// `src/lib/errors.test.ts` 新增 fixture 逐字同源（Task 9 实测捕获，spec §2.2 v0.6 回填）。
#[test]
fn rejection_payload_matches_frontend_fixture() {
    // 窗口形态（Task 9 实测捕获）：与 src/lib/errors.test.ts 新增 fixture 逐字同源
    const WINDOW_MISMATCH_REJECT: &str = "demo_ping not allowed on window \"other\", webview \"other\", URL: local\n\nallowed on: [windows: \"main\", URL: local]\n\nreferenced by: capability: default, permission: allow-demo-ping";
    // Spike-2 全局形态（spec §2.2 回填）：命令无任何 capability 授权时的拒绝形状
    const GLOBAL_REJECT: &str =
        "probe_ping not allowed. Permissions associated with this command: allow-probe-ping";

    let (app, _main) = app_with_main_window();
    let other = other_window(&app);
    let raw = reject_text(
        &other,
        "demo_ping",
        serde_json::json!({"echo": "hi", "fail": null}),
    );

    // ③ 的原始窗口形态串（运行时捕获）→ SHELL_UNAUTHORIZED
    assert_eq!(
        normalized_code(&raw),
        "SHELL_UNAUTHORIZED",
        "③ 的原始拒绝串必须被 §2.2 规则归一化为 SHELL_UNAUTHORIZED：{raw}"
    );
    // 窗口形态映射锁（与 errors.test.ts fixture 逐字同源）
    assert_eq!(
        normalized_code(WINDOW_MISMATCH_REJECT),
        "SHELL_UNAUTHORIZED",
        "窗口形态 ACL 拒绝必须归一化为 SHELL_UNAUTHORIZED（与 errors.test.ts fixture 同源）：{WINDOW_MISMATCH_REJECT}"
    );
    // Spike-2 全局形态映射锁
    assert_eq!(
        normalized_code(GLOBAL_REJECT),
        "SHELL_UNAUTHORIZED",
        "Spike-2 全局形态 ACL 拒绝必须归一化为 SHELL_UNAUTHORIZED：{GLOBAL_REJECT}"
    );
}

/// #1b（三层错误测试之运行时层）：`demo_ping(fail:true)` 的真实 reject 载荷内层恰为
/// 四字段 DTO `{code, message, traceId, retryable}`、`code == "BIZ_DEMO_PING_FAILED"`、无 `cause`。
/// B6 裁定：外层形态未实测（对象或 JSON 字符串），若为字符串先解析——**内层断言不弱化**。
#[test]
fn fail_command_rejects_with_four_field_dto() {
    let (_app, main) = app_with_main_window();
    let payload = reject_payload(
        &main,
        "demo_ping",
        serde_json::json!({"echo": null, "fail": true}),
    );

    // 外层若为 JSON 字符串则先解析（B6 留空间），否则原样取内层
    let inner: serde_json::Value = match payload.as_str() {
        Some(s) => serde_json::from_str(s)
            .unwrap_or_else(|e| panic!("外层为字符串但不是 JSON：{e}；raw={s}")),
        None => payload.clone(),
    };

    let obj = inner
        .as_object()
        .unwrap_or_else(|| panic!("reject 载荷内层必须是 JSON 对象：{inner}"));
    let keys: BTreeSet<&str> = obj.keys().map(String::as_str).collect();
    let expected: BTreeSet<&str> = ["code", "message", "traceId", "retryable"]
        .into_iter()
        .collect();
    assert_eq!(
        keys, expected,
        "内层 DTO 恰为四字段 {{code,message,traceId,retryable}}：{inner}"
    );
    assert_eq!(
        obj["code"], "BIZ_DEMO_PING_FAILED",
        "fail 故障注入的业务错误码（后端错误码封闭表）：{inner}"
    );
    assert!(
        !obj.contains_key("cause"),
        "cause 仅内部排障保留、永不进 FrontendError DTO：{inner}"
    );

    // 强于简报下限（沿 contract/invoke 既有断言先例）：traceId 8 位小写 hex、retryable false
    let trace_id = obj["traceId"].as_str().expect("traceId 为字符串");
    assert_eq!(trace_id.len(), 8, "traceId 须为 8 位 hex：{inner}");
    assert!(
        trace_id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
        "traceId 须为小写 hex：{inner}"
    );
    assert_eq!(
        obj["retryable"], false,
        "fail 故障注入 retryable 须为 false：{inner}"
    );
}

/// 断言⑥（模块 2 T5，spec D4）：窗口域壳命令 `window_is_maximized` 的未授权拒绝——
/// 未授权窗口 `other`（label 不在 capability `windows = ["main"]` 内）调用必须被 ACL 拒绝：
/// **含** 窗口形态特征 `not allowed on window`、**含** 授权引用 `allow-window-is-maximized`
/// （capability: default），且**不含** `Command not found`（= `collect_commands!` 已注册，
/// 拒绝确来自 ACL 而非注册面断裂）。命令取只读的 `window_is_maximized`：即便 ACL 失守
/// 也不会在 `other` 窗口上产生窗口操作副作用。
#[test]
fn window_command_unauthorized_window_is_rejected() {
    let (app, _main) = app_with_main_window();
    let other = other_window(&app);
    let raw = reject_text(&other, "window_is_maximized", serde_json::json!({}));
    assert!(
        raw.contains("not allowed on window"),
        "窗口命令拒绝串必须含窗口形态 ACL 特征（spec §2.2，模块 2 T5）：{raw}"
    );
    assert!(
        raw.contains("allow-window-is-maximized"),
        "窗口命令拒绝串必须含被拒命令的授权引用（capability: default, permission: allow-window-is-maximized）：{raw}"
    );
    assert!(
        !raw.contains("Command not found"),
        "窗口命令拒绝串不得含未注册特征（否则是 collect_commands! 断裂而非 ACL 拒绝）：{raw}"
    );
}
