//! 边界探针（Task 10，spec §4 #5 / §2.4 铁律 / B10）——crate 方向、命令宏分布表、统一入口
//! 三类**静态文本断言**，把「壳边界双守护」的另一半（跨层边界）钉成机器红线。
//!
//! 三类断言（对应简报 Task 10 Step 1）：
//! ① **crate 方向**（spec §4 #5）：读 workspace 三份 `Cargo.toml` 文本——
//!    `shellbench-shell-core` 的 `[dependencies]` 不含 `tauri-shell-bench`（禁止向上依赖）；
//!    `shellbench-contract` 依赖走 **allowlist**（serde/specta 族）——零框架依赖，
//!    `tauri` / `tauri-shell-bench` / `shellbench-shell-core` 出现即红。
//! ② **命令宏分布表（裁定）**：`#[tauri::command]` 仅许出现在 `src-tauri/**` 与
//!    `crates/shell-core/**`（Task 4 的 `app_info` 在 shell-core）；`crates/contract/**` 与
//!    前端 `src/`（排除 `src/generated/**`）出现即红。业务命令只在 `src-tauri/**`——
//!    shell-core 侧命令名必须落在壳命令注册表内（归属表 spec §2.4）。
//! ③ **统一入口（B10，兑现 spec §2.4「统一入口可被探针检查」）**：含 `#[tauri::command]` 的
//!    函数体必须路由到 wrapper 的**全限定精确串**（A2，spec §2）——src-tauri 侧
//!    `shellbench_shell_core::invoke(`、shell-core 侧 `crate::invoke::invoke(`；
//!    `use` 兜底/子串匹配一律不认，**绕过 wrapper 直接返回即红**（命令函数体只有一行调
//!    wrapper，接口五问五答裁定）。
//!
//! 断言全部只读工作区（worktree clean 门禁：测试不得写工作区）；不引入 toml 依赖，
//! `Cargo.toml` 按文本解析（与 probes.rs `permission_refs` 同口径）。

use std::path::{Path, PathBuf};

/// workspace 根（= `src-tauri/` 的父目录）：三份 Cargo.toml 与前端目录的定位基准。
fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("CARGO_MANIFEST_DIR 应有父目录（workspace 根）")
        .to_path_buf()
}

/// 读文本文件（断言消息带路径，便于 CI 定位）。
fn read_text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("读取 {} 失败：{e}", path.display()))
}

/// 扫描跳过的目录（构建产物/依赖缓存/生成物——生成物由漂移测试管，不归边界探针）。
const SKIP_DIRS: &[&str] = &["target", "node_modules", "gen", "generated", "dist", ".git"];

/// 边界探针关心的源码扩展名。
const CODE_EXTS: &[&str] = &["rs", "ts", "tsx"];

/// 递归收集源码文件（跳过 `SKIP_DIRS`）。
fn collect_code_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        std::fs::read_dir(dir).unwrap_or_else(|e| panic!("读取目录失败 {}：{e}", dir.display()));
    for entry in entries {
        let entry = entry.expect("读取目录项失败");
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            collect_code_files(&path, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| CODE_EXTS.contains(&e))
        {
            out.push(path);
        }
    }
}

/// workspace 根的相对路径（断言消息可读化）。
fn rel_display(path: &Path) -> String {
    path.strip_prefix(workspace_root())
        .unwrap_or(path)
        .display()
        .to_string()
        .replace('\\', "/")
}

/// 解析 `Cargo.toml` 依赖段的**依赖名**（`name = ...` / `name.workspace = true` 取键名）。
/// A3（spec §2）：**段名以 `dependencies` 结尾即视为依赖段**——裸 `dependencies` /
/// `*-dependencies`（dev、build）/ `*.dependencies`（target 段）三形态全覆盖，
/// dev/build 段不得回归；子表（如 `[dependencies.serde]`）段名以 crate 名结尾，
/// 仍按段外忽略（文本解析口径，不引 toml 依赖）。
fn dep_names(manifest: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut in_deps = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            let section = line.trim_start_matches('[').trim_end_matches(']');
            in_deps = section.ends_with("dependencies");
            continue;
        }
        if !in_deps || line.starts_with('#') {
            continue;
        }
        if let Some((key, _)) = line.split_once('=') {
            // `serde.workspace = true` 形态取 `.` 前的键名
            let key = key.trim().split('.').next().unwrap_or("").trim();
            if !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
            {
                names.push(key.to_string());
            }
        }
    }
    names
}

/// 命令宏标记前缀（A1，spec §2）——**不含闭合符**：裸形态 `#[tauri::command]` 与带参形态
/// `#[tauri::command(rename_all = "...")]` 同时命中。三处同步使用（`is_command_marker` /
/// `has_command_marker` / `command_fns` 的 `match_indices`），不得再出现任何依赖闭合符
/// `]`+换行的排除逻辑（否则带参形态被自己刚启用的规则再拒一次，等于没修）。
const COMMAND_MARKER_PREFIX: &str = "#[tauri::command";

/// 命令宏标记 = **行首锚定**（A1，spec §2）：所在行 `trim_start()` 后以
/// `#[tauri::command` 前缀开头（= `text[..].trim_start().starts_with("#[tauri::command")`）。
///
/// 行首锚定的理由：本探针自己的注释/字符串里也写着 `#[tauri::command]` 字样，
/// 若按子串匹配会把探针文件误判为命令文件、随后花括号配平必炸；注释行（`//`/`///`/`//!`）
/// 与字符串/引用行因 trim 后不以 `#` 开头而天然排除，真实属性必在行首（允许缩进）。
/// 用字符边界校验而非行偏移计算，CRLF/LF 检出差异下均成立。
fn is_command_marker(text: &str, start: usize) -> bool {
    if !text[start..].starts_with(COMMAND_MARKER_PREFIX) {
        return false;
    }
    let before_on_line = text[..start].rsplit(['\n', '\r']).next().unwrap_or("");
    before_on_line.trim().is_empty()
}

/// 命令函数（`#[tauri::command]` 修饰）的函数名 + 函数体全文（含属性后签名到配平右花括号）。
struct CommandFn {
    name: String,
    region: String,
}

/// 抽取文本中全部 `#[tauri::command]` 命令（只认行首锚定标记，见 `is_command_marker`）：
/// 函数名取属性后的 `fn <name>`；
/// 函数体从签名后第一个 `{` 起做花括号配平（本仓库命令体花括号成对，
/// 含 `format!("{..} {..}")` / `json!({})` 等平衡字面量——若引入不成对字面量须换解析器）。
fn command_fns(text: &str) -> Vec<CommandFn> {
    let mut out = Vec::new();
    for (start, _) in text.match_indices(COMMAND_MARKER_PREFIX) {
        if !is_command_marker(text, start) {
            continue;
        }
        let rest = &text[start..];
        let name = rest
            .split("fn ")
            .nth(1)
            .and_then(|after| after.split(['(', '<']).next())
            .unwrap_or("")
            .trim()
            .to_string();
        let body_start = rest.find('{').unwrap_or_else(|| {
            panic!("`{name}` 命令函数体缺失 `{{`（签名换行/宏包裹形态需同步本解析）")
        });
        let mut depth = 0usize;
        let mut end = None;
        for (i, ch) in rest[body_start..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(body_start + i + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = end.unwrap_or_else(|| panic!("`{name}` 命令函数体花括号未配平"));
        out.push(CommandFn {
            name,
            region: rest[..end].to_string(),
        });
    }
    out
}

/// 文本是否含命令宏标记（行首锚定口径，见 `is_command_marker`）。
fn has_command_marker(text: &str) -> bool {
    text.match_indices(COMMAND_MARKER_PREFIX)
        .any(|(start, _)| is_command_marker(text, start))
}

/// 全部含 `#[tauri::command]` 的源码文件（路径 + 文本）——三类断言共用一份扫描结果。
///
/// 扫描面 = `crates/**` + `src-tauri/**` + 前端 `src/**`（`src/generated/**` 已被
/// `SKIP_DIRS` 排除——生成物由漂移测试管）；断言扫描非空，防「扫不到 = 假绿」。
fn command_files() -> Vec<(PathBuf, String)> {
    let root = workspace_root();
    let mut files = Vec::new();
    collect_code_files(&root.join("crates"), &mut files);
    collect_code_files(&root.join("src-tauri"), &mut files);
    collect_code_files(&root.join("src"), &mut files);
    files.sort();

    let hits: Vec<(PathBuf, String)> = files
        .into_iter()
        .filter_map(|p| {
            let text = read_text(&p);
            // 只认行首锚定的属性标记（见 is_command_marker 口径）
            has_command_marker(&text).then_some((p, text))
        })
        .collect();
    assert!(
        !hits.is_empty(),
        "扫描面内未发现任何 `#[tauri::command]`——扫描断根或命令全被绕过，两种都必须红"
    );
    hits
}

// ===========================================================================
// ① crate 方向探针（spec §4 #5）——contract ← shell-core ← src-tauri 单向。
// ===========================================================================

/// 壳命令注册表（spec §2.4 归属表；本批 spec
/// `docs/superpowers/specs/2026-12-28-module2-window-design.md` **D4 决议**落地登记面——
/// 注册表变更即该决议的登记）：shell-core 只许壳命令，业务命令只在 src-tauri 加。
/// 新增壳命令 = 过决议并更新本表（探针让「顺手加业务命令进 shell-core」过不了门）。
/// 模块 2 T5 终值 **7**（`app_info` + `window_ready` + 窗口域五件，裁定 L1）。
const SHELL_COMMANDS: &[&str] = &[
    "app_info",
    "window_ready",
    "window_minimize",
    "window_maximize",
    "window_close",
    "window_is_maximized",
    "window_start_dragging",
];

/// contract 依赖 allowlist（Task 10 简报 Step 1 裁定）：serde/specta 族（含 dev-dep `serde_json`）。
/// contract 是**契约单一事实源、零框架依赖**——本表之外任何依赖名一律红。
const CONTRACT_DEP_ALLOWLIST: &[&str] = &["serde", "serde_json", "specta"];

/// 断言 contract 清单依赖合规（零框架依赖禁名 + allowlist）——测试① 的 contract 分支。
///
/// 接受清单**文本**而非路径：诱导违规测试喂合成清单（零仓内违规文件），
/// 工作区扫描测试喂真实 `crates/contract/Cargo.toml`——同一套判定，杜绝「测试绕过实现」。
fn assert_contract_dep_direction(contract_manifest: &str) {
    let contract_deps = dep_names(contract_manifest);
    for forbidden in ["tauri", "tauri-shell-bench", "shellbench-shell-core"] {
        assert!(
            !contract_deps.iter().any(|d| d == forbidden),
            "crates/contract 的依赖含 {forbidden}——contract 零框架依赖被破坏（spec §4 #5），\
             实际依赖：{contract_deps:?}"
        );
    }
    for dep in &contract_deps {
        assert!(
            CONTRACT_DEP_ALLOWLIST.contains(&dep.as_str()),
            "crates/contract 出现 allowlist 外依赖 `{dep}`——contract 只许 serde/specta 族\
             （Task 10 简报 Step 1 裁定）；新依赖须过决议后更新 CONTRACT_DEP_ALLOWLIST，实际依赖：{contract_deps:?}"
        );
    }
}

#[test]
fn crate_dependency_direction_holds() {
    let root = workspace_root();

    // shell-core：依赖段不含 `tauri-shell-bench`（禁止向上依赖，spec §2.4 铁律）——
    // `dep_names` 收 dependencies/dev/build 全段：方向违规在任何段出现都算红（强于简报的 `[dependencies]` 口径）
    let shell_core = read_text(&root.join("crates/shell-core/Cargo.toml"));
    let shell_deps = dep_names(&shell_core);
    assert!(
        !shell_deps.iter().any(|d| d == "tauri-shell-bench"),
        "crates/shell-core 的依赖段含 tauri-shell-bench——crate 方向违规（spec §4 #5）：\
         方向只能是 contract ← shell-core ← src-tauri，实际依赖：{shell_deps:?}"
    );

    // contract：依赖 allowlist（serde/specta 族）之外一律红 + 禁名明示（spec §2.2/§2.4：零框架依赖）
    let contract = read_text(&root.join("crates/contract/Cargo.toml"));
    assert_contract_dep_direction(&contract);

    // src-tauri：方向接线完整性——应用层经可移植双 crate 接线（三件套注册面所在）
    let app = read_text(&root.join("src-tauri/Cargo.toml"));
    let app_deps = dep_names(&app);
    for expected in ["shellbench-contract", "shellbench-shell-core"] {
        assert!(
            app_deps.iter().any(|d| d == expected),
            "src-tauri 的 [dependencies] 缺 {expected}——方向接线断链（contract ← shell-core ← src-tauri），\
             实际依赖：{app_deps:?}"
        );
    }
}

// ===========================================================================
// ② 命令宏分布表（裁定）——`#[tauri::command]` 只许 src-tauri/** 与 crates/shell-core/**。
// ===========================================================================

/// 断言单文件命令宏分布合规——测试② 的逐文件逻辑。
///
/// 接受 `(path, text)`：诱导违规测试注入合成文本（零仓内违规文件），
/// 工作区扫描测试喂真实文件——同一套判定，杜绝「测试绕过实现」。
fn assert_distribution_for_file(path: &Path, text: &str) {
    let rel = rel_display(path);

    // 分布表：仅 src-tauri/** 与 crates/shell-core/**（Task 10 简报 Step 1 裁定）
    let allowed = rel.starts_with("src-tauri/") || rel.starts_with("crates/shell-core/");
    assert!(
        allowed,
        "`#[tauri::command]` 出现在 {rel}——分布表违规：仅许 src-tauri/** 与 crates/shell-core/**"
    );

    // 契约层与前端显式禁令（断言消息独立，违规一眼定位层级）
    assert!(
        !rel.starts_with("crates/contract/"),
        "`#[tauri::command]` 出现在契约层 {rel}——contract 零框架依赖（spec §2.2/§2.4）"
    );
    assert!(
        !rel.starts_with("src/"),
        "`#[tauri::command]` 出现在前端 {rel}（generated 已排除）——命令定义属 Rust 侧（spec §2.4 归属表）"
    );

    // 业务命令仅 src-tauri/**：shell-core 侧命令名须在壳命令注册表内
    if rel.starts_with("crates/shell-core/") {
        for cmd in command_fns(text) {
            assert!(
                SHELL_COMMANDS.contains(&cmd.name.as_str()),
                "crates/shell-core 的 `{}` 不在壳命令注册表 SHELL_COMMANDS 内——\
                 业务命令只许 src-tauri/**（spec §2.4 归属表）；新增壳命令须过决议并更新注册表",
                cmd.name
            );
        }
    }
}

#[test]
fn command_macro_distribution_matches_table() {
    let root = workspace_root();
    for (path, text) in command_files() {
        assert_distribution_for_file(&path, &text);
    }

    // 壳命令实例确在扫描面内（Task 4 的 app_info 在 shell-core——非空面校验）
    assert!(
        root.join("crates/shell-core/src/app_info.rs").is_file(),
        "缺 crates/shell-core/src/app_info.rs——壳命令落点与分布表不符"
    );
}

// ===========================================================================
// ③ 统一入口探针（B10）——命令函数体只有一行调 wrapper，绕过即红。
// ===========================================================================

/// 断言单文件统一入口路由合规——测试③ 的逐文件逻辑。
///
/// 接受 `(path, text)`：诱导违规测试注入合成文本（零仓内违规文件），
/// 工作区扫描测试喂真实文件——同一套判定，杜绝「测试绕过实现」。
fn assert_unified_entry_for_file(path: &Path, text: &str) {
    let rel = rel_display(path);
    let fns = command_fns(text);
    assert!(
        !fns.is_empty(),
        "{rel} 含 `#[tauri::command]` 属性却解析不出命令函数——属性形态变化需同步本探针"
    );
    for cmd in &fns {
        // A2（spec §2 方案①，裁定采纳）：命令体只认 wrapper 的**全限定精确串**——
        // `use` 兜底与 `invoke(` 子串匹配一律移除，影子名（本地 `let invoke = ...` /
        // `my_invoke(` 等）路径彻底关闭。src-tauri 侧须为 `shellbench_shell_core::invoke(`，
        // shell-core 侧须为 `crate::invoke::invoke(`（两个调用点已改全限定形态）。
        if rel.starts_with("src-tauri/") {
            assert!(
                cmd.region.contains("shellbench_shell_core::invoke("),
                "{rel}::{} 的函数体不含 `shellbench_shell_core::invoke(`——绕过统一入口 wrapper\
                 （spec §2.4：命令函数体只有一行调 wrapper；A2：仅认全限定精确串，use 兜底已废）",
                cmd.name
            );
        } else if rel.starts_with("crates/shell-core/") {
            assert!(
                cmd.region.contains("crate::invoke::invoke("),
                "{rel}::{} 的函数体不含 `crate::invoke::invoke(`——绕过 shell-core 统一入口 wrapper\
                 （B10；A2：仅认全限定精确串，use 兜底已废）",
                cmd.name
            );
        } else {
            panic!(
                "{rel}::{} 落在命令宏分布表之外——统一入口探针无法判定 wrapper 归属（分布表见断言②）",
                cmd.name
            );
        }
    }
}

#[test]
fn command_bodies_route_through_unified_entry() {
    for (path, text) in command_files() {
        assert_unified_entry_for_file(&path, &text);
    }
}

// ===========================================================================
// ④ B 组探针补强（spec §3 B1/B2）——窗口 label 静态断言 + 跨语言特征段三方比对。
// ===========================================================================

/// 捕获断言核心 panic 的消息（诱导/篡改测试共用）：`Some(消息)` = 探针判红（违规被截获），
/// `None` = 探针放行（= 规避洞/漂移漏检）。测试断言 `Some` 且消息指向对应红线。
fn violation_of(f: impl FnOnce() + std::panic::UnwindSafe) -> Option<String> {
    std::panic::catch_unwind(f).err().and_then(|payload| {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
    })
}

/// B1（T6-3，spec §3）：断言 `tauri.conf.json` 文本的 `app.windows` 存在 `label == "main"`。
///
/// 用 serde_json 严格解析（JSON 手写文本切分不可靠；serde_json 已是本 crate 既有依赖）。
/// 接受 conf **文本**：篡改模拟喂合成文本（零仓内违规文件），工作区测试喂真实 conf——
/// 同一套判定，杜绝「测试绕过实现」。
fn assert_window_label_main(conf: &str) {
    let value: serde_json::Value =
        serde_json::from_str(conf).unwrap_or_else(|e| panic!("tauri.conf.json 不是合法 JSON：{e}"));
    let labels: Vec<&str> = value
        .get("app")
        .and_then(|app| app.get("windows"))
        .and_then(|windows| windows.as_array())
        .map(|windows| {
            windows
                .iter()
                .filter_map(|w| w.get("label").and_then(|l| l.as_str()))
                .collect()
        })
        .unwrap_or_else(|| panic!("tauri.conf.json 缺 app.windows 数组（或形状不符）"));
    assert!(
        labels.contains(&"main"),
        "app.windows 缺 label == \"main\" 的窗口——capability windows = [\"main\"] 与配置漂移会迟到运行时才红\
（T6-3/B1），实际 labels：{labels:?}"
    );
}

/// 模块 2 T2（spec D1/D7）：断言 `tauri.conf.json` 文本的 `app.windows[0]`（label == "main"）
/// 为 P0 冻结的无边框创建形态——`decorations === false`、`visible === false`、
/// `minWidth === 960`、`minHeight === 640`、`label === "main"`（D1 声明式 conf 落定，
/// D7 静态断言红→绿；Task 7 DoD 引用本测试）。
///
/// serde_json 严格解析（同 B1 口径），接受 conf **文本**：篡改模拟喂合成文本（零仓内违规
/// 文件），工作区测试喂真实 conf——同一套判定，杜绝「测试绕过实现」。
fn assert_window_shape_frameless(conf: &str) {
    let value: serde_json::Value =
        serde_json::from_str(conf).unwrap_or_else(|e| panic!("tauri.conf.json 不是合法 JSON：{e}"));
    let window = value
        .get("app")
        .and_then(|app| app.get("windows"))
        .and_then(|windows| windows.as_array())
        .and_then(|windows| windows.first())
        .unwrap_or_else(|| {
            panic!("tauri.conf.json 缺 app.windows 数组或为空（windows[0] 不存在）")
        });

    assert_eq!(
        window.get("label").and_then(|l| l.as_str()),
        Some("main"),
        "app.windows[0] label 必须为 \"main\"（与 B1/capability windows 逐字一致）——实际：{:?}",
        window.get("label")
    );
    assert_eq!(
        window.get("decorations").and_then(|d| d.as_bool()),
        Some(false),
        "app.windows[0] decorations 必须为 false（P0 无边框形态，spec D1/D7）——实际：{:?}",
        window.get("decorations")
    );
    assert_eq!(
        window.get("visible").and_then(|v| v.as_bool()),
        Some(false),
        "app.windows[0] visible 必须为 false（揭示三路兜底的起点，spec D1/D7）——实际：{:?}",
        window.get("visible")
    );
    assert_eq!(
        window.get("minWidth").and_then(|w| w.as_u64()),
        Some(960),
        "app.windows[0] minWidth 必须为 960（spec D1/D7）——实际：{:?}",
        window.get("minWidth")
    );
    assert_eq!(
        window.get("minHeight").and_then(|h| h.as_u64()),
        Some(640),
        "app.windows[0] minHeight 必须为 640（spec D1/D7）——实际：{:?}",
        window.get("minHeight")
    );
}

/// B2（T9-3，spec §3）特征段三方比对的**固定基准**：spec §2.2 归一化码表固定串——
/// 冻结竖井 spec `docs/superpowers/specs/2026-12-23-vertical-slice-design.md` §2.2。
/// markdown 装饰（`**`/反引号）包裹使「从文档逐字提取」不可靠，故按「常量名 → 固定串」表
/// 逐字照抄，文档侧以**存在性**校验为第三条腿（三方 = errors.ts / acl_tests.rs / 冻结 spec）。
const SPEC_FEATURE_MARKERS: [(&str, &str); 3] = [
    ("ACL_MARKER", "Permissions associated with this command"),
    ("ACL_WINDOW_MARKER", "not allowed on window"),
    ("NOT_FOUND_MARKER", "Command not found"),
];

/// 提取源码中的 `const <name> = '<value>'`（TS）/ `const <name>: &str = "<value>"`（Rust）
/// 形态常量值：行首 `const ` 锚定 + 名字边界校验（防 `ACL_MARKER` 撞 `ACL_MARKER_X`），
/// 取 `=` 后首个引号对之间的文本（特征段常量均为无转义简单字符串，见 B3 同款假设口径）。
fn extract_const_value(src: &str, name: &str) -> Option<String> {
    for line in src.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("const ") else {
            continue;
        };
        if !rest.starts_with(name) {
            continue;
        }
        let after_name = &rest[name.len()..];
        if after_name
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            continue;
        }
        let Some(eq) = after_name.find('=') else {
            continue;
        };
        let value = after_name[eq + 1..].trim();
        let Some(quote) = value.chars().next() else {
            continue;
        };
        if quote != '"' && quote != '\'' {
            continue;
        }
        let value = &value[1..];
        let Some(end) = value.find(quote) else {
            continue;
        };
        return Some(value[..end].to_string());
    }
    None
}

/// B2（T9-3，spec §3）：`src/lib/errors.ts` 与 `src-tauri/src/acl_tests.rs` 的三个特征段
/// 常量必须与 spec §2.2 固定串**三方一致**——任一漂移即红（Rust 侧不再是无防线的手工镜像）。
/// 接受三方源码文本：篡改模拟喂合成文本（零仓内违规文件），工作区测试喂真实文件——同一套判定。
fn assert_feature_markers_match(ts_src: &str, rust_src: &str, spec_src: &str) {
    for (name, fixed) in SPEC_FEATURE_MARKERS {
        let ts = extract_const_value(ts_src, name)
            .unwrap_or_else(|| panic!("src/lib/errors.ts 缺常量 {name}——前端特征段提取失败"));
        let rs = extract_const_value(rust_src, name).unwrap_or_else(|| {
            panic!("src-tauri/src/acl_tests.rs 缺常量 {name}——Rust 侧特征段提取失败")
        });
        assert_eq!(
            ts, fixed,
            "{name} 在 src/lib/errors.ts 的值与 spec §2.2 固定串不一致——前端归一化特征段漂移：{ts:?} vs {fixed:?}"
        );
        assert_eq!(
            rs, fixed,
            "{name} 在 src-tauri/src/acl_tests.rs 的值与 spec §2.2 固定串不一致——Rust 侧归一化特征段漂移：{rs:?} vs {fixed:?}"
        );
        assert!(
            spec_src.contains(fixed),
            "冻结 spec §2.2 缺固定串 {fixed:?}（{name} 的权威值）——三方比对的 spec 腿断裂"
        );
    }
}

/// B1（T6-3，spec §3）：`src-tauri/tauri.conf.json` 的 `app.windows` 必须存在
/// `label == "main"` 的窗口（capability `windows = ["main"]` 与窗口 label 逐字一致，
/// 否则 ACL 拒绝所有命令——配置漂移不再迟到 Task 8/9 运行时才红）。
#[test]
fn window_label_main_is_asserted() {
    let conf = read_text(&workspace_root().join("src-tauri/tauri.conf.json"));
    assert_window_label_main(&conf);

    // 篡改模拟（测试内存活，零仓内污染）：去掉 main label 的合成 conf 必须判红——自证断言非空转
    let tampered = conf.replace("\"label\": \"main\"", "\"label\": \"other\"");
    assert_ne!(
        tampered, conf,
        "篡改模拟未生效：tauri.conf.json 中找不到 `\"label\": \"main\"`"
    );
    let msg = violation_of(|| assert_window_label_main(&tampered));
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("main")),
        "缺 label main 的配置必须被判红（B1 自证）——放行即断言空转，实际：{msg:?}"
    );
}

/// 模块 2 T2（spec D1/D7）：`tauri.conf.json` `app.windows[0]` 的无边框创建形态静态断言
/// ——`decorations:false` / `visible:false` / `minWidth:960` / `minHeight:640` / `label:"main"`
/// 五字段逐字钉死（P0 冻结形态，Task 7 DoD 引用本测试名）。
#[test]
fn window_shape_is_frameless() {
    let conf = read_text(&workspace_root().join("src-tauri/tauri.conf.json"));
    assert_window_shape_frameless(&conf);

    // 篡改模拟（测试内存活，零仓内污染）：五字段任一漂移必须判红——自证断言非空转。
    // 布尔/数值/字符串三类型各取一例（decorations/minWidth/label），同一套判定。
    let tampered = conf.replace("\"decorations\": false", "\"decorations\": true");
    assert_ne!(
        tampered, conf,
        "篡改模拟未生效：tauri.conf.json 中找不到 `\"decorations\": false`"
    );
    let msg = violation_of(|| assert_window_shape_frameless(&tampered));
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("decorations")),
        "decorations 漂移必须判红（D1 无边框自证）——放行即断言空转，实际：{msg:?}"
    );

    let tampered = conf.replace("\"minWidth\": 960", "\"minWidth\": 1024");
    assert_ne!(
        tampered, conf,
        "篡改模拟未生效：tauri.conf.json 中找不到 `\"minWidth\": 960`"
    );
    let msg = violation_of(|| assert_window_shape_frameless(&tampered));
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("minWidth")),
        "minWidth 漂移必须判红（D1 最小尺寸自证）——放行即断言空转，实际：{msg:?}"
    );

    let tampered = conf.replace("\"label\": \"main\"", "\"label\": \"other\"");
    assert_ne!(
        tampered, conf,
        "篡改模拟未生效：tauri.conf.json 中找不到 `\"label\": \"main\"`"
    );
    let msg = violation_of(|| assert_window_shape_frameless(&tampered));
    assert!(
        msg.as_deref().is_some_and(|m| m.contains("label")),
        "label 漂移必须判红（与 B1 同源自证）——放行即断言空转，实际：{msg:?}"
    );
}

/// B2（T9-3，spec §3）：`src/lib/errors.ts` 与 `src-tauri/src/acl_tests.rs` 的三个特征段
/// 常量必须与 spec §2.2 固定串三方一致——任一漂移即红（Rust 侧不再是无防线的手工镜像）。
#[test]
fn feature_markers_match_across_languages() {
    let root = workspace_root();
    let ts = read_text(&root.join("src/lib/errors.ts"));
    let rust = read_text(&root.join("src-tauri/src/acl_tests.rs"));
    let spec = read_text(&root.join("docs/superpowers/specs/2026-12-23-vertical-slice-design.md"));
    assert_feature_markers_match(&ts, &rust, &spec);

    // 篡改模拟（测试内存活，零仓内污染）：三方任一漂移都必须判红——自证比对非空转
    let tampered_ts = ts.replace("not allowed on window", "not allowed on windowX");
    let msg = violation_of(|| assert_feature_markers_match(&tampered_ts, &rust, &spec));
    assert!(
        msg.as_deref()
            .is_some_and(|m| m.contains("ACL_WINDOW_MARKER")),
        "errors.ts 特征段漂移必须判红（B2 自证）——实际：{msg:?}"
    );

    let tampered_rust = rust.replace("Command not found", "CommandNotFound");
    let msg = violation_of(|| assert_feature_markers_match(&ts, &tampered_rust, &spec));
    assert!(
        msg.as_deref()
            .is_some_and(|m| m.contains("NOT_FOUND_MARKER")),
        "acl_tests.rs 特征段漂移必须判红（B2 自证）——实际：{msg:?}"
    );

    let tampered_spec = spec.replace(
        "Permissions associated with this command",
        "PERMISSIONS_MARKER_STRIPPED",
    );
    let msg = violation_of(|| assert_feature_markers_match(&ts, &rust, &tampered_spec));
    assert!(
        msg.as_deref()
            .is_some_and(|m| m.contains("Permissions associated with this command")),
        "spec §2.2 固定串缺失必须判红（B2 三方之 spec 腿自证）——实际：{msg:?}"
    );
}

// ===========================================================================
// 诱导违规测试（A 组 T10-1，spec §2）——统一入口探针三条规避路径必须判红。
// 诱导违规内容一律**测试内合成文本**（零仓内违规文件，worktree clean 门禁）；
// 注入方式 = 把合成 `(path, text)` / 清单文本喂给上面抽出的断言核心。
// ===========================================================================

#[cfg(test)]
mod induced_tests {
    use super::*;

    /// A1 诱导：带参命令宏 `#[tauri::command(rename_all = "camelCase")]`（行首）放契约层——
    /// 精确串匹配下完全不可见（分布表逃逸）；行首锚定后必须识别为命令宏并判分布表违规。
    #[test]
    fn param_form_command_marker_detected() {
        // 合成文本用 `\n` 转义拼接（非多行 raw string）：诱导行不得在**本文件**里
        // 以行首形态出现——否则工作区扫描会把探针文件自己判成命令文件（自污染）。
        let text = concat!(
            "#[tauri::command(rename_all = \"camelCase\")]\n",
            "pub fn evil_cmd() -> Result<(), String> {\n",
            "    Ok(())\n",
            "}\n",
        );
        assert!(
            has_command_marker(text),
            "带参命令宏必须识别为命令宏（A1：行首锚定 `#[tauri::command` 前缀，不依赖闭合符 `]`）"
        );
        let fns = command_fns(text);
        assert_eq!(
            fns.len(),
            1,
            "带参命令宏必须解析出命令函数（分布表/统一入口共用抽取）"
        );
        assert_eq!(fns[0].name, "evil_cmd", "命令名必须从带参形态签名中抽出");
        let msg = violation_of(|| {
            assert_distribution_for_file(Path::new("crates/contract/src/evil.rs"), text)
        });
        assert!(
            msg.as_deref().is_some_and(|m| m.contains("分布表违规")),
            "契约层的带参命令必须被分布表判违规——探针放行 = 洞，实际：{msg:?}"
        );
    }

    /// A2 诱导：文件级 `use shellbench_shell_core::invoke;` + 命令体本地影子
    /// `let invoke = other; invoke()`（无全限定）——use 兜底/子串匹配下放行（影子 invoke 逃逸）；
    /// 兜底删除后只认全限定精确串，必须判统一入口违规。
    #[test]
    fn shadow_invoke_route_is_flagged() {
        let text = concat!(
            "use shellbench_shell_core::invoke;\n",
            "\n",
            "#[tauri::command]\n",
            "pub fn shadow_cmd() -> Result<(), String> {\n",
            "    let invoke = other;\n",
            "    invoke()\n",
            "}\n",
        );
        let msg = violation_of(|| {
            assert_unified_entry_for_file(Path::new("src-tauri/src/commands/mod.rs"), text)
        });
        assert!(
            msg.as_deref().is_some_and(|m| m.contains("统一入口")),
            "影子 invoke 必须被统一入口断言判违规（A2：只认 `shellbench_shell_core::invoke(` / \
             `crate::invoke::invoke(` 两种全限定精确串）——实际：{msg:?}"
        );
    }

    /// A3 诱导：contract 清单把 `tauri` 塞进 `[target.'cfg(...)'.dependencies]`——
    /// 精确段名下整段落入「段外忽略」（allowlist 逃逸）；段名 `ends_with("dependencies")`
    /// 后必须被扫描并判零框架依赖违规。附 dev/build 段不得回归（A3 验收明示）。
    #[test]
    fn target_cfg_dependencies_scanned() {
        let manifest = "[target.'cfg(unix)'.dependencies]\ntauri = \"2\"\n";
        let msg = violation_of(|| assert_contract_dep_direction(manifest));
        assert!(
            msg.as_deref().is_some_and(|m| m.contains("tauri")),
            "target 依赖段必须被扫描并判违规（A3）——探针放行 = 洞，实际：{msg:?}"
        );

        // 三形态全覆盖（A3）：裸 `dependencies` / `*-dependencies`（dev、build）/
        // `*.dependencies`（target 段，含 `*.dev-dependencies`）——任一段落回「段外忽略」即红。
        for section in [
            "[dependencies]",
            "[dev-dependencies]",
            "[build-dependencies]",
            "[target.'cfg(windows)'.dev-dependencies]",
            "[target.'cfg(unix)'.build-dependencies]",
        ] {
            let text = format!("{section}\nserde = \"1\"\n");
            assert!(
                dep_names(&text).iter().any(|d| d == "serde"),
                "{section} 段必须被扫描（A3：段名 ends_with(\"dependencies\")，dev/build 段不得回归）"
            );
        }
    }
}
