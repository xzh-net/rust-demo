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
//!    函数体必须含 `invoke(`（调 wrapper）——src-tauri 侧须为 `shellbench_shell_core::invoke`
//!    （全限定或 `use` 后调用），shell-core 侧须为 `crate::invoke::invoke`；
//!    **绕过 wrapper 直接返回即红**（命令函数体只有一行调 wrapper，接口五问五答裁定）。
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

/// 解析 `Cargo.toml` 三个依赖段的**依赖名**（`name = ...` / `name.workspace = true` 取键名）。
/// 只认精确段名 `[dependencies]` / `[dev-dependencies]` / `[build-dependencies]`；
/// 子表（如 `[dependencies.serde]`）不落在本仓库形态内，按段外忽略（文本解析口径，不引 toml 依赖）。
fn dep_names(manifest: &str) -> Vec<String> {
    const SECTIONS: &[&str] = &[
        "[dependencies]",
        "[dev-dependencies]",
        "[build-dependencies]",
    ];
    let mut names = Vec::new();
    let mut in_deps = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_deps = SECTIONS.contains(&line);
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

/// 命令宏标记 = **独立成行**的 `#[tauri::command]`（前后仅空白）。
///
/// 行级口径的理由：本探针自己的注释/字符串里也写着 `#[tauri::command]` 字样，
/// 若按子串匹配会把探针文件误判为命令文件、随后花括号配平必炸；
/// 真实属性必独立成行（仓库代码风格一致），注释行/字符串行因带前后文本而不等值。
/// 用字符边界校验而非行偏移计算，CRLF/LF 检出差异下均成立。
fn is_command_marker(text: &str, start: usize) -> bool {
    let end = start + "#[tauri::command]".len();
    let before = text[..start]
        .chars()
        .next_back()
        .is_none_or(|c| matches!(c, '\n' | '\r' | ' ' | '\t'));
    let after = text[end..]
        .chars()
        .next()
        .is_none_or(|c| matches!(c, '\n' | '\r'));
    before && after
}

/// 命令函数（`#[tauri::command]` 修饰）的函数名 + 函数体全文（含属性后签名到配平右花括号）。
struct CommandFn {
    name: String,
    region: String,
}

/// 抽取文本中全部 `#[tauri::command]` 命令（只认标记行）：函数名取属性后的 `fn <name>`；
/// 函数体从签名后第一个 `{` 起做花括号配平（本仓库命令体花括号成对，
/// 含 `format!("{..} {..}")` / `json!({})` 等平衡字面量——若引入不成对字面量须换解析器）。
fn command_fns(text: &str) -> Vec<CommandFn> {
    let mut out = Vec::new();
    for (start, _) in text.match_indices("#[tauri::command]") {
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

/// 文本是否含命令宏标记（独立成行口径，见 `is_command_marker`）。
fn has_command_marker(text: &str) -> bool {
    text.match_indices("#[tauri::command]")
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
            // 只认独立成行的属性标记（见 is_command_marker 口径）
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

/// 壳命令注册表（spec §2.4 归属表）：shell-core 只许壳命令，业务命令只在 src-tauri 加。
/// 新增壳命令 = 过决议并更新本表（探针让「顺手加业务命令进 shell-core」过不了门）。
const SHELL_COMMANDS: &[&str] = &["app_info"];

/// contract 依赖 allowlist（Task 10 简报 Step 1 裁定）：serde/specta 族（含 dev-dep `serde_json`）。
/// contract 是**契约单一事实源、零框架依赖**——本表之外任何依赖名一律红。
const CONTRACT_DEP_ALLOWLIST: &[&str] = &["serde", "serde_json", "specta"];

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
    let contract_deps = dep_names(&contract);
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

#[test]
fn command_macro_distribution_matches_table() {
    let root = workspace_root();
    for (path, text) in command_files() {
        let rel = rel_display(&path);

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
            for cmd in command_fns(&text) {
                assert!(
                    SHELL_COMMANDS.contains(&cmd.name.as_str()),
                    "crates/shell-core 的 `{}` 不在壳命令注册表 SHELL_COMMANDS 内——\
                     业务命令只许 src-tauri/**（spec §2.4 归属表）；新增壳命令须过决议并更新注册表",
                    cmd.name
                );
            }
        }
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

#[test]
fn command_bodies_route_through_unified_entry() {
    for (path, text) in command_files() {
        let rel = rel_display(&path);
        let fns = command_fns(&text);
        assert!(
            !fns.is_empty(),
            "{rel} 含 `#[tauri::command]` 属性却解析不出命令函数——属性形态变化需同步本探针"
        );
        for cmd in &fns {
            // 函数体必须含 `invoke(`（wrapper 调用）——绕过 wrapper 直接构造返回值即红
            assert!(
                cmd.region.contains("invoke("),
                "{rel}::{} 的函数体不含 `invoke(`——绕过统一入口 wrapper（spec §2.4：命令函数体只有一行调 wrapper）",
                cmd.name
            );
            // wrapper 归属：src-tauri 侧须为 `shellbench_shell_core::invoke`（全限定或 use 后调用），
            // shell-core 侧须为 `crate::invoke::invoke`——本地重定义同名 `invoke` 即红
            if rel.starts_with("src-tauri/") {
                let routed = cmd.region.contains("shellbench_shell_core::invoke(")
                    || (text.contains("use shellbench_shell_core::invoke;")
                        && cmd.region.contains("invoke("));
                assert!(
                    routed,
                    "{rel}::{} 未路由到 `shellbench_shell_core::invoke`——统一入口唯一（spec §2.4 wrapper 归属表），\
                     调用须全限定或 `use shellbench_shell_core::invoke` 后调用",
                    cmd.name
                );
            } else if rel.starts_with("crates/shell-core/") {
                assert!(
                    text.contains("use crate::invoke::invoke;")
                        || cmd.region.contains("crate::invoke::invoke("),
                    "{rel}::{} 未路由到 shell-core 自身 wrapper `crate::invoke::invoke`（B10）",
                    cmd.name
                );
            }
        }
    }
}
