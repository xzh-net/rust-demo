# 探针/测试加固批 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 关闭统一入口探针的三条可规避路径并补齐探针/测试/依赖三类欠账，使红线在模块 2 命令增殖前恢复应有强度。

**Architecture:** 纯加固——探针匹配规则重写（行首锚定 / 双精确路径 / dependencies 后缀）、新增静态与跨语言断言、前端断言强度补强、dev-dep 归位；零功能、零决议变更。

**Tech Stack:** Rust 1.100.1 / Tauri 2.13.1 / vitest / GitHub Actions（Windows-only）

**Spec:** `docs/superpowers/specs/2026-12-25-probe-hardening-design.md`（**v0.2 已过审**，含附录 A 分诊台账）——本计划所有修法值从 spec §2–§5 引用，执行者须同读；冻结文档（设计文档 v0.10 / spec v0.7）只读不改。

## Global Constraints

- **零功能、零决议变更**：执行中发现规格问题 → 停下报告，走 T(n+1) 或 spec 预留条款裁决，**不许就地改冻结文档**。
- **诱导违规内容不得入仓**：所有规避形态用合成字符串/临时目录构造，仓内扫描面任何时刻保持全绿；诱导违规测试 = 新规则的 RED→GREEN 载体。
- **RED 证据粘贴实际输出**（流程规则），不留叙述体。
- 提交前 `cargo fmt --check`（漂移先 `cargo fmt`）；`cargo clippy --locked --all-targets -- -D warnings`；全链 = fmt + clippy + `cargo test --locked` + `npm run build` + `npm test` + `git status --porcelain` 空。
- 提交信息中文用无 BOM 消息文件（write 工具或 `[IO.File]::WriteAllText(..., [Text.UTF8Encoding]::new($false))`）；push 失败重试 ≤2 后本地提交注明；约定式前缀 `test(shell):` / `fix(shell):` / `chore(shell):`。
- **硬顺序**：本批过审合并前，模块 2 不得新增任何命令（spec 头部声明）。
- D 组逃生口：cargo 双段/feature 统一/宏引用导致编译失败 → 回滚该项并把实测原因写进报告，**不许硬闯**。
- A 组修法精确值（spec §2，一字不差）：A1 = 行首锚定 `trim_start().starts_with("#[tauri::command")` 三处同步（`is_command_marker`/`has_command_marker`/`command_fns`）、废弃闭合符排除；A2 = 删除 use 兜底、只认 `shellbench_shell_core::invoke(`（src-tauri）与 `crate::invoke::invoke(`（shell-core）两种精确串；A3 = 段名以 `dependencies` 结尾即扫描（裸/`*-`/`*.` 三形态），dev/build 段不得回归。

## Review Focus

1. **A 组是红线强度变更——现有绿测试若因此变红，说明原断言比想象更松**：修复方向是补强度，**不许为恢复绿色而放宽新规则**（spec §7 明令）。钉子：Task 1 Step 2 的三诱导测试 + 全量探针回归。
2. **A2 全限定改造的遗漏面**：调用点漏改 → 编译红；探针与实现规则不同源 → 假红或假绿。钉子：Task 1 对 `commands/mod.rs` 与 `app_info.rs` 的 grep 自证 + 探针/实现同文件对照。
3. **C5 必须双侧同批**：只扩 vitest include 不改围栏 → 新 `.test.tsx` 被当生产源扫（误红）；只改围栏不扩 include → 冒烟测试被静默跳过（假绿）。钉子：Task 3 的 tsx 冒烟 + 围栏排除断言成对提交。
4. **D1 feature 拆分的 workspace 统一风险**：`tauri` 在 dependencies 与 dev-dependencies 双段的 features 合并行为可能与预期不符。钉子：Task 4 逃生口——测试编译红即回滚并记录实测原因。
5. **C6 的 pick 改动不得破坏既有归一化语义**：四案例 + 裸 `not allowed` 陷阱必须原样保持绿。钉子：Task 3 Step 1 先跑既有测试确认基线，改后全绿。

---

### Task 1: A 组——统一入口探针匹配规则加固（红线）

**Files:**
- Modify: `src-tauri/src/boundary_probe.rs`（`is_command_marker` / `has_command_marker` / `command_fns` / 依赖段解析 + 新测试）
- Modify: `src-tauri/src/commands/mod.rs`、`crates/shell-core/src/app_info.rs`（调用点改全限定路径）
- Test: 同文件 `#[cfg(test)]`（合成文本，零仓内违规文件）

**Interfaces:**
- Consumes: 现有探针结构（`SECTIONS`、`command_files()`、分布表/方向/统一入口三断言）
- Produces: 三种规避形态的识别能力（带参命令宏 / 影子 invoke / target 依赖段）；调用点全限定形态——后续任务的探针基线

- [x] **Step 1: 写三个诱导违规测试（当前实现下应红——证明洞存在）**

测试名照录（合成文本传入探针核心函数，**不写入任何仓内文件**）：
- `param_form_command_marker_detected`：文本含 `#[tauri::command(rename_all = "camelCase")]`（行首）→ 分布表逻辑必须识别为命令宏（当前精确串匹配 → 红）
- `shadow_invoke_route_is_flagged`：合成命令体 `let invoke = other; invoke()`（无全限定）→ 统一入口断言必须判违规（当前 use 兜底/子串 → 绿 = 洞，此测红）
- `target_cfg_dependencies_scanned`：合成 Cargo 文本含 `[target.'cfg(unix)'.dependencies]` + `tauri = "2"` → contract 方向断言必须判违规（当前段外忽略 → 绿 = 洞，此测红）

若探针核心当前不可注入文本（只读文件），**先做最小重构**：把匹配/断言逻辑抽为接受 `(path, text)` 的函数，文件扫描只做收集——重构本身不改语义，既有测试保持绿。

- [x] **Step 2: 粘贴 RED 输出**（三测逐个的失败信息）

- [x] **Step 3: 实现 A1/A2/A3（spec §2 精确值）**
  - A1：三处改行首锚定，删除依赖闭合符 `]`+换行的旧排除
  - A2：删 use 兜底；探针只认 `shellbench_shell_core::invoke(` / `crate::invoke::invoke(`；**两个调用点改全限定**（`commands/mod.rs` 的 demo_ping、`app_info.rs` 的 app_info——若 shell-core 侧本就是模块内直调，改为 `crate::invoke::invoke(`）
  - A3：段名 `ends_with("dependencies")`；确认裸/`*-`/`*.` 三形态

- [x] **Step 4: GREEN**——三诱导测试绿 + **全量既有探针/测试回归绿**（若既有测试变红：判断是"原断言更松"的发现 → 补强该断言，报告记录；禁止放宽新规则）

- [x] **Step 5: 门禁 + 提交**：fmt / clippy / `cargo test --locked` / npm 双件 → `test(shell): 统一入口探针匹配规则加固（带参宏/影子 invoke/target 依赖段，spec A1-A3）` → push（提交 `59012e6`）

---

### Task 2: B 组——探针补强（label 静态断言 / 跨语言 marker / 假设注释 / 临时清理）

**Files:**
- Modify: `src-tauri/src/boundary_probe.rs` 或 `src-tauri/src/probes.rs`（B1/B2 新断言 + B3 注释）
- Modify: 漂移测试所在文件（B4 清理）

**Interfaces:**
- Consumes: Task 1 的匹配重构（探针核心可注入）
- Produces: `window_label_main_is_asserted`、`feature_markers_match_across_languages`、`temp_bindings_cleaned_up` 三个新测试；B3 假设注释

- [x] **Step 1: 写失败测试**
  - `window_label_main_is_asserted`：读 `src-tauri/tauri.conf.json`，断言 `app.windows` 存在 `label == "main"`（当前无 → 红）
  - `feature_markers_match_across_languages`：从 `src/lib/errors.ts` 提取三个特征段常量（`Permissions associated with this command` / `not allowed on window` / `Command not found`），与 Rust 侧常量（acl_tests/errors 中的对应串）+ spec §2.2 固定串**三方比对**（构造不一致 → 红的机制自证：测试内做一次篡改模拟断言会红）
  - `temp_bindings_cleaned_up`：漂移测试跑完后其临时文件不存在（当前无清理 → 红）

- [x] **Step 2: RED 粘贴**

- [x] **Step 3: 实现**——B1 conf JSON 断言；B2 跨语言比对函数；B3 在 `permission_refs` 注释写准两条真实假设（值为无转义引号简单字符串；首个 `permissions=` 即真键）+ 违反时失败形态；B4 漂移测试两分支末尾 `let _ = std::fs::remove_file(&tmp);`

- [x] **Step 4: GREEN + 门禁 + 提交**：`test(shell): 探针补强（窗口 label 静态断言/跨语言 marker 漂移/解析假设/临时清理）` → push（提交 `b019111` + 评审修复 `3840703`/`f7bfec5`）

---

### Task 3: C 组——前端测试卫生与围栏（6 项）

**Files:**
- Modify: `vite.config.ts`（include 扩展）、`src/probes.test.ts`（围栏排除扩展）、`src/lib/errors.ts`（C6 pick）、`src/lib/errors.test.ts`（C2/C4/C6）、`src/lib/format.test.ts`（C3）
- Create: `src/smoke.test.tsx`（C5 冒烟，证明 include 生效）

**Interfaces:**
- Consumes: Task 7 生成物的四字段形状（既有）
- Produces: `truncation_is_exactly_400`、`format_output_labels_fields`、`from_shell_passthrough_values`、`normalize_picks_four_fields_only`、`tsx_smoke_runs` 新测试

- [x] **Step 1: 基线确认**——`npm test` 当前 10 绿（记录，改后必须仍含这些用例）

- [x] **Step 2: 写失败测试**
  - C4 `from_shell_passthrough_values`：四字段**值**逐一断言（code/message/retryable 与构造一致，traceId 形态）
  - C6 `normalize_picks_four_fields_only`：透传含额外键（如 `cause`）的对象 → 输出**恰四键**（当前原样透传 → 红）
  - C5 `tsx_smoke_runs`：真实 `.test.tsx` 文件内一个 trivial 断言——**当前 include 不含 .tsx → 该文件不被执行 = 红**（用 `expect(vi.getVisibleTestCount?...)` 不可靠——改为：冒烟文件内 `expect(true).toBe(true)` 之外，另在 `probes.test.ts` 断言 vitest 收集的测试文件列表包含 `smoke.test.tsx`（若 API 不可得，则以"include 扩展后该文件被执行"的等价机制实现——实现者选可验证方案并在报告说明）
  - C1/C2/C3 对既有测试的**加固改造**（正则 `/fail\s*:\s*true/`、`toBe(400)`、带标签精确子串 + 样本 os 改 `Windows_NT x64 <release>` 格式）——先改断言（可能红）再看实现是否需跟

- [x] **Step 3: RED 粘贴**

- [x] **Step 4: 实现**——C5 **双侧同批**：`vite.config.ts` include → `src/**/*.test.{ts,tsx}` **且** `probes.test.ts` 围栏排除 → `.test.{ts,tsx}`；C6 errors.ts 改防御性 pick 四字段；C1-C3 断言落地

- [x] **Step 5: GREEN**——`npm test` 全绿（**既有 10 用例 + 陷阱用例必须原样保持**）+ `npm run build` 绿

- [x] **Step 6: 提交**：`test(shell): 前端测试卫生与围栏加固（fail 正则/400 精确/格式标签/值透传/pick/tsx 围栏双侧）` → push（提交 `5948953`；push 待网络恢复）

---

### Task 4: D 组——依赖归位 + 验收回填（批次收口）

**Files:**
- Modify: `crates/shell-core/Cargo.toml`、`src-tauri/Cargo.toml`（D1/D2 搬迁 + serde 实验）
- Modify: `docs/superpowers/specs/2026-12-25-probe-hardening-design.md`（§6 打勾 + 修订行）

**Interfaces:**
- Consumes: 前三任务全部绿
- Produces: dev-dep 归位的两份 manifest；spec 验收回填

- [x] **Step 1: D1——tauri test feature 归位**
  - 两 crate：`[dependencies]` 的 tauri 去掉 `features = ["test"]`，`[dev-dependencies]` 加 `tauri = { version = "2.13.1", features = ["test"] }`
  - `cargo test --locked` 验证（单测仍可用 `tauri::test`）
  - **逃生口**：若编译/feature 统一失败 → 回滚该 crate，报告记录实测错误与结论（另一 crate 照做）

- [x] **Step 2: D2——serde_json 归位 + serde 移除实验**
  - `serde_json` 移 `[dev-dependencies]`（版本逐字）
  - **实验**：`serde` 从 `[dependencies]` 移除 → `cargo test --locked`：
    - 绿 → 保留移除，报告记录（宏未引用）
    - 红（`#[tauri::command]` 宏按 `::serde::` 引用）→ 回滚 serde，报告记录实测错误——**两种结果都是合格交付**

- [x] **Step 3: 全链终验**：fmt / clippy / `cargo test --locked` / `cargo build --locked` / `npm ci` / `npm run build` / `npm test` / `git status --porcelain` 空

- [x] **Step 4: 推送 + CI 确认**（双 job 绿；失败重试 ≤2 后注明）——run #25/#26 双 job success

- [x] **Step 5: 验收回填（T13 硬规则②）**
  - spec §6 验收清单逐项打勾 + 每项补证据（提交号/CI run）
  - spec 修订记录加行：`v0.3（实施回填）`，版本头按 T16 同步规则升 v0.3
  - **只做勾选/行追加，不改任何规格文字**

- [x] **Step 6: 终提交**：`chore(shell): 加固批完成——依赖归位与验收回填（spec v0.3）` → push → 确认 CI 绿（`9973841`，run #26 success）

---

## 完成定义（对照 spec §6）

spec §6 六项验收逐项对应：诱导违规红证据（Task 1 Step 2/4）、既有零回归 + 新断言 RED→GREEN（Task 2/3）、全链门禁（各任务 Step + Task 4 Step 3）、CI 双 job 绿（Task 4 Step 4）、零冻结文档改动（各任务约束 + Task 4 Step 5 仅勾选/行）、RED 粘贴（各任务）。执行完毕即满足 spec DoD，**模块 2 批次设计解锁**。
