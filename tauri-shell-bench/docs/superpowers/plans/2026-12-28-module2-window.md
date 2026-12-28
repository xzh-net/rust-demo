# 模块 2 窗口与揭示 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 落实 P0 无边框窗口最小可用形态（自绘三按钮 + 自定义拖拽）、确定性揭示三路兜底、崩溃限次语义、窗口域命令归壳层，前置关闭图标开放项。

**Architecture:** conf 声明式窗口（`visible:false`/`decorations:false`/min 960×640）+ shell-core 新增窗口域命令（contract → 三件套 → capability → bindings 全链）+ 纯函数状态机（揭示/崩溃限次）+ 前端 WindowControls。七任务顺序交付，每任务 TDD + 全链门禁 + 评审。

**Tech Stack:** Rust 1.100.1 / Tauri 2.13.1 / tauri-specta rc.30 / React 19 + vitest 5 / GitHub Actions（Windows-only）

**Spec:** `docs/superpowers/specs/2026-12-28-module2-window-design.md`（**v0.2 已批准**）——执行者须同读；D1–D8 决策与 §6 DoD 是本计划权威输入。

## Global Constraints

- **T5 语义参照**：可读老项目 `window.ts` 参照语义，**代码零复用**；新代码/文档零老项目路径与引用（grep 红线：`electron-shell-bench|node-demo|xuzhihao|D:\\|https?://|上游|老项目|参考源`——本批新增/修改的 `.rs`/`.ts`/`.tsx`/`.md`/`.json` 全适用）。
- **capability 零 `core:window` 条目**（spec §3/Q1）：拖拽/双击/按钮全走本仓命令；验收 grep 自证。
- **前端零直连** `@tauri-apps/api`/`__TAURI`（围栏红线）；窗口域命令五件 + `window_ready` 归 `crates/shell-core`（spec D4 决议，作者 2026-12-28 签核），统一入口 `crate::invoke::invoke(`（A2 形态）。
- **三件套四处同步缺一即红**（预期防线非障碍）：`src-tauri/build.rs` AppManifest → `capabilities/default.toml` → `main.rs` `specta_builder` `collect_commands!`（泛型命令写 `::<R>`，同 `app_info::<R>` 先例）→ `REGENERATE_BINDINGS=1` 重生成 `src/generated/bindings.ts` 入库。
- **`SHELL_COMMANDS` 注册表**（`boundary_probe.rs:219`）随新壳命令同步。**裁定 L1**：spec D4/DoD 的「+5/注册表=5」按 D4 五命令读；`window_ready` 依 spec R4 授权加入 → 注册表终值 **7**（`app_info` + 6），回填时 spec 修订行注记。
- RED 证据粘贴实际输出；诱导违规只用合成文本；冻结文档（设计文档/竖井 spec/加固批 spec/本批 spec）只读——**设计文档仅任务 7 按 D8 做 T(n+1) 追加草稿 + §8/§7 勾选**，其余一字不动。
- 门禁（`tauri-shell-bench` 下）：`cargo fmt --check` / `cargo clippy --locked --all-targets -- -D warnings` / `cargo test --locked` / `cargo build --locked` / `npm run build` / `npm test` / `git status --porcelain` 空；退出码一律 `$LASTEXITCODE` 直读。
- 提交信息中文无 BOM（write 工具 + `git commit -F`）；每任务一提交（或实现+修复各一）；push 由主会话核验后执行（网络故障重试 ≤2 注明）。
- **逃生口（D 组同款）**：mock 环境无法承载的窗口操作 / `tauri icon` 源格式 / 揭示接线 API——失败即回滚该项、实测原因入报告，**不许硬闯**；两种结果都是合格交付。
- **裁定 L2（前端测试口径）**：不引 jsdom/testing-library（零新依赖）——组件测 = 纯逻辑单测 + `smoke.test.tsx` 同款导入冒烟；渲染观感留 R3 人工确认与模块期 e2e。

## Review Focus

（spec 隐含但无任务测试覆盖的失败模式，逐条钉到任务步骤）

1. **三件套四处同步的遗漏面**（改一处漏三处 → ACL 拒绝或漂移红）→ Task 5 Step 4 四处 checklist 逐项 + 漂移测试实跑。
2. **壳命令红线**（新命令漏注册表 / A2 形态写错 → 探针红或假绿）→ Task 5 Step 5 注册表断言 + grep 自证 `crate::invoke::invoke(`。
3. **揭示状态机的并发与泄漏**（三路竞态重复显示、自愈定时器悬挂）→ Task 3 Step 2 纯函数穷举三路到达序 + 幂等 + 自愈触发条件测试。
4. **capability 膨胀**（顺手引入 `core:default`/`core:window`）→ Task 6 Step 3 capability 全文 grep 断言。
5. **图标生成物与登记漂移**（重跑 `npm run icon` 后 conf/产物不一致）→ Task 1 Step 4 一致性断言（产物存在 + `bundle.icon` 逐项对得上）。

---

### Task 1: 图标开放项关闭（spike + 占位源图 + 脚本 + 断言）

**Files:**
- Create: `src-tauri/icon-source.svg`（占位源图）、`package.json` scripts 增 `icon`
- Modify: `src-tauri/icons/*`（生成物）、`src-tauri/tauri.conf.json`（`bundle.icon` 登记）、`src-tauri/src/probes.rs`（一致性断言）

**Interfaces:**
- Consumes: spec D6；现有 `bundle.active:false`（不动）
- Produces: `npm run icon` 一条命令可重生成；`icon_artifacts_registered` 断言（Task 7 DoD 引用）

- [ ] **Step 1: Spike——`tauri icon` 源格式**
  Run: `npx tauri icon --help`（及对 svg 试跑一次）
  Expected: 确认 svg 是否支持；**不支持则退 PNG 1024**（源图落 `src-tauri/icon-source.png`，脚本参数同步）；结论写进报告（DoD「源格式 spike 结论回填」）

- [ ] **Step 2: 写失败测试** `icon_artifacts_registered`（`src-tauri/src/probes.rs`，B1 同款静态断言）
  断言：① 源图文件存在 ② `tauri.conf.json` `bundle.icon` 数组非空且逐项指向存在的 `src-tauri/icons/` 文件 ③ `package.json` 含 `"icon":` 脚本且指向源图路径
  Run: `cargo test --locked icon_artifacts_registered` → Expected: **FAIL**（当前无脚本/无登记——RED）

- [ ] **Step 3: 实现**——自绘占位 SVG（1024×1024、双色几何、无文字：如深底圆角方 + 浅色几何主体，具体图形实现者定，约束=无外部素材/无文字依赖）→ `package.json` 加 `"icon": "tauri icon src-tauri/icon-source.svg"`（或 png，按 Step 1）→ 跑 `npm run icon` → 生成物入库 → `bundle.icon` 按实际产物登记

- [ ] **Step 4: GREEN + 一致性核**
  Run: `cargo test --locked icon_artifacts_registered` → PASS；**重跑 `npm run icon` 后 `git status --porcelain` 无 diff**（生成确定性 = 防漂移自证）

- [ ] **Step 5: 门禁 + 提交**：全链 → `feat(shell): 图标开放项关闭——占位源图与 npm run icon 脚本（模块 2 T1）`

---

### Task 2: 无边框窗口创建参数落定（conf + 静态断言）

**Files:**
- Modify: `src-tauri/tauri.conf.json`（windows[0]）、`src-tauri/src/boundary_probe.rs` 或 `probes.rs`（静态断言）

**Interfaces:**
- Consumes: spec D1/D7；Task 1 未触碰 windows[0]
- Produces: `window_shape_is_frameless` 断言（Task 7 DoD 引用）

- [ ] **Step 1: 写失败测试** `window_shape_is_frameless`：读 conf 断言 `decorations === false`、`visible === false`、`minWidth === 960`、`minHeight === 640`、`label === "main"`（与既有 `window_label_main_is_asserted` 同文件同款）
  Run: `cargo test --locked window_shape_is_frameless` → **FAIL**（RED，四字段当前缺失）

- [ ] **Step 2: RED 粘贴**

- [ ] **Step 3: 实现**——conf windows[0] 加 `"decorations": false, "visible": false, "minWidth": 960, "minHeight": 640`

- [ ] **Step 4: GREEN**——新断言绿 + 全量既有探针回归绿

- [ ] **Step 5: 门禁 + 提交**：`feat(shell): 无边框窗口创建参数与静态断言（模块 2 T2）`

---

### Task 3: 确定性揭示三路兜底（纯状态机 + 就绪命令 + 接线）

**Files:**
- Create: `crates/shell-core/src/reveal.rs`（纯状态机 + 单测）、`crates/shell-core/src/window_ready.rs` 或并入 `window.rs`（就绪命令）
- Modify: `crates/shell-core/src/lib.rs`（模块/根导出）、`src-tauri/build.rs`、`src-tauri/src/main.rs`（collect + setup/on_page_load 接线）、`src-tauri/capabilities/default.toml`、`src/main.tsx`（就绪信号）、`src/generated/bindings.ts`（重生成）

**Interfaces:**
- Consumes: spec D2（三路语义 + `REVEAL_TIMEOUT_MS=10_000` + `REVEAL_ASSERT_MS=1_000` 钉死）；Task 2 的 `visible:false` 起步
- Produces: `reveal_state` 纯函数（单测）；`window_ready` 命令（三件套第 1 批同步，`SHELL_COMMANDS` +1）；前端 double-rAF 就绪信号

- [ ] **Step 1: 写失败测试**（`reveal.rs` `#[cfg(test)]`，纯函数穷举；**`lib.rs` 同步加 `mod reveal;` + 导出**——否则测试不被编译，非 RED）
  - `first_of_three_paths_wins_and_others_noop`：三路（Ready/Timeout/Load）**任意到达序**（6 排列）→ 恰触发一次显示动作
  - `load_failure_still_reveals`：Load(Err) 路径 → 显示
  - `self_heal_assert_schedules_once`：显示后 1s 自愈断言恰注册一次，二次触发不再注册
  - Run: `cargo test --locked reveal_` → **FAIL**（模块不存在，编译红 E0425——沿本仓 RED 先例）

- [ ] **Step 2: RED 粘贴**

- [ ] **Step 3: 实现纯状态机**——`RevealState`（幂等汇聚：首路触发 `show` 回调，余路 no-op；自愈 = 显示后 `REVEAL_ASSERT_MS` 再断言可见、不可见则再 show；两常数按 D2 逐字）；定时器/回调以注入 trait 或闭包形式传入（纯逻辑零 tauri 依赖，可单测）

- [ ] **Step 4: 就绪命令 + 三件套第 1 批**——`window_ready`（shell-core，`crate::invoke::invoke("window","ready",...)`，返回 `contract::WindowOk`——**contract 类型本步先加**：`WindowOk { ok: bool }` + `MaximizedState { maximized: bool }`（camelCase serde + specta::Type，随用随到，Task 5 复用））→ build.rs AppManifest +`"window_ready"` → capability +`allow-window-ready` → `collect_commands![shellbench_shell_core::window_ready::<R>]` → bindings 重生成 → `SHELL_COMMANDS` = `["app_info", "window_ready"]`

- [ ] **Step 5: 接线**——`main.rs`：setup 钩子起 `RevealState`（10s 超时路）+ `.on_page_load`（Load 路，成败都触发）；`window_ready` 命令触发 Ready 路；`src/main.tsx` App 挂载后 double-`requestAnimationFrame` → 调 `windowReady()`（错误只记不抛）

- [ ] **Step 6: GREEN + 门禁 + 提交**——全链 + 三方一致/统一入口/分布探针全绿 → `feat(shell): 确定性揭示三路兜底与就绪命令（模块 2 T3）`

---

### Task 4: 崩溃限次语义（spike + 纯函数；接线按 D3 退路）

**Files:**
- Create: `crates/shell-core/src/crash_guard.rs`（纯函数 + 单测）
- Modify: `crates/shell-core/src/lib.rs`；spike 证据入报告

**Interfaces:**
- Consumes: spec D3（退路 (a) 为主路径）；`CRASH_RELOAD_LIMIT=1`、`REVEAL_ASSERT_MS=1_000` 延迟语义
- Produces: `should_reload(reason, reloads) -> Option<u8>` 类纯函数（单测）；spike 证据 + T(n+1) 素材（Task 7 消费）

- [ ] **Step 1: Spike——崩溃事件可用性实证**
  Run: 对本地 cargo registry 的 `tauri-2.13.1`/`wry-0.58.2` 源码 grep（`render.*crash|process.*gone|ProcessFailed|webview.*crash` 等）
  Expected: 大概率零命中（builder check 预查结论）→ **走退路 (a)**，grep 输出原样入报告；**若意外命中可用 API → 升级为全量接线（按原语义），报告注明**

- [ ] **Step 2: 写失败测试**（`crash_guard.rs`；**`lib.rs` 同步加 `mod crash_guard;`**——同 T3，先声明后引用即编译红）
  - `non_clean_exit_under_limit_reloads`：reason=`"crashed"`、reloads=0 → `Some(1)`
  - `limit_one_blocks_second`：reloads=1 → `None`
  - `clean_exit_never_reloads`：reason=`"clean-exit"` → `None`
  - Run: `cargo test --locked crash_guard` → **FAIL**（编译红）

- [ ] **Step 3: RED 粘贴 + 实现**——纯计数语义函数（延迟 1s 语义在函数注释钉死，接线延后）

- [ ] **Step 4: GREEN + 门禁 + 提交**——全链 → `feat(shell): 崩溃限次语义纯函数与 spike 证据（模块 2 T4）`；报告含 spike 输出与「接线延后 + T(n+1) 素材」段

---

### Task 5: 窗口域命令五件归壳层（contract → 三件套 → 注册表 → 测试）

**Files:**
- Create: `crates/shell-core/src/window.rs`（五命令）
- Modify: `crates/shell-core/src/lib.rs`（根导出，同 `app_info` 形态）、`crates/contract/src/payloads.rs`（Task 3 已加两类型则复用）、`src-tauri/build.rs`、`src-tauri/src/main.rs`、`src-tauri/capabilities/default.toml`、`src/generated/bindings.ts`、`src-tauri/src/boundary_probe.rs`（`SHELL_COMMANDS`）、`src-tauri/src/acl_tests.rs`（负向覆盖）

**Interfaces:**
- Consumes: Task 3 的 `WindowOk`/`MaximizedState` 与三件套第 1 批先例；spec D4（作者决议）
- Produces: 五命令全链；`SHELL_COMMANDS` = `["app_info","window_ready","window_minimize","window_maximize","window_close","window_is_maximized","window_start_dragging"]`（=7，裁定 L1）

- [ ] **Step 1: 写失败测试**
  - shell-core 单测：`maximize_toggles_and_reports_state`（mock window 下 toggle 语义 + 返回 `MaximizedState`；**逃生口**：mock 不承载窗口操作 → 回滚该项、记录实测错误，语义改由 T6 人工确认承载）、`window_ok_shape_serializes`（contract：`WindowOk`/`MaximizedState` JSON 键 = `ok`/`maximized`）
  - Run: `cargo test --locked window_` → **FAIL**（RED）

- [ ] **Step 2: RED 粘贴**

- [ ] **Step 3: 实现五命令**——`window.rs` 每命令 `#[tauri::command] pub fn window_xxx<R: tauri::Runtime>(window: tauri::Window<R>) -> Result<..., FrontendError>`，体 = `crate::invoke::invoke("window", "<action>", || {...})`；`tauri::Error` → `ShellError`（按 `contract/error.rs` 现有构造器选最贴切）；`window_start_dragging` 调 `window.start_dragging()`

- [ ] **Step 4: 三件套四处同步（Review Focus 1）**——build.rs +5 → capability +`allow-window-{minimize,maximize,close,is-maximized,start-dragging}` → `collect_commands!` +5（`::<R>`）→ `REGENERATE_BINDINGS=1 cargo test --locked bindings` 重生成入库；**checklist 逐项贴报告**

- [ ] **Step 5: 注册表 + 探针回归（Review Focus 2）**——`SHELL_COMMANDS` 更新为 7 项（裁定 L1）→ grep 自证：shell-core 新文件内统一入口全为 `crate::invoke::invoke(`（零 `shellbench_shell_core::invoke(`）→ 全量探针绿（分布/统一入口/三方一致/依赖方向）

- [ ] **Step 6: ACL 负向**——按 `acl_tests.rs` 既有模式新增一条窗口命令的未授权拒绝断言

- [ ] **Step 7: 门禁 + 提交**：全链 → `feat(shell): 窗口域命令五件归壳层（模块 2 T5）`

---

### Task 6: 前端 WindowControls + 自定义拖拽 + 就绪消费核验

**Files:**
- Create: `src/components/WindowControls.tsx`（或 `src/lib/` 同级，实现者按现有布局定）、对应 `.test.ts` 纯逻辑测试
- Modify: `src/main.tsx`（挂载 + 拖拽区）、`src/probes.test.ts`（若围栏需同步——预期不需）

**Interfaces:**
- Consumes: Task 5 五命令的 bindings（`windowMinimize/windowMaximize/windowClose/windowIsMaximized/windowStartDragging`——以生成物实际名为准）、Task 3 的 `windowReady`
- Produces: 最小可用三按钮 + mousedown 拖拽 + 双击最大化；`capability 零 core:window` 自证（DoD）

- [ ] **Step 1: 写失败测试**（纯逻辑，裁定 L2——零新依赖）
  - `maximized_state_flips_from_command_return`：以 `windowMaximize` 返回值驱动按钮态的纯函数（初始 false → toggle 序列断言）
  - `controls_render_smoke`：`WindowControls` 模块可导入且导出组件函数存在（`smoke.test.tsx` 同款）
  - Run: `npm test` → **FAIL**（RED）

- [ ] **Step 2: RED 粘贴**

- [ ] **Step 3: 实现组件**——三按钮（title/aria 标签齐）：最小化 → `windowMinimize()`、最大化 → `windowMaximize()` 回填态、关闭 → `windowClose()`；拖拽区 `onMouseDown`（仅主键）→ `windowStartDragging()`、`onDoubleClick` → `windowMaximize()`；标题栏区域挂 `data-*` 类名便于定位（**不用** `data-tauri-drag-region`）

- [ ] **Step 4: capability 红线自证（Review Focus 4）**
  Run: `git grep -n "core:" -- tauri-shell-bench/src-tauri/capabilities/` → Expected: **零命中**；`git grep -n "@tauri-apps/api\|__TAURI" -- tauri-shell-bench/src` → 零命中（围栏回归）

- [ ] **Step 5: GREEN + 人工确认项记录**——全链绿；**R3 人工确认**（无边框观感/拖拽热区/双击判定）在报告列清单待作者执行，标注「未确认不阻塞提交、阻塞 Task 7 验收」

- [ ] **Step 6: 门禁 + 提交**：→ `feat(shell): 自绘窗口按钮与自定义拖拽（模块 2 T6）`

---

### Task 7: 批次收口（验收 + T(n+1) 起草 + 回填 + CI）

**Files:**
- Modify: `docs/设计文档.md`（**仅**：§8 图标开放项关闭注记、§7 模块 2 行勾选、T(n+1) 新条目起草、修订记录行 + T16 头行同步）、本批 spec（§6 勾选 + 修订行）
- 无代码改动（发现问题回对应任务修）

**Interfaces:**
- Consumes: Task 1-6 全绿 + 各报告证据
- Produces: 批次完成态（设计 §7 模块验收 7 项过检）

- [ ] **Step 1: 全链终验**——fmt/clippy/`cargo test --locked`/`cargo build --locked`/`npm ci`/`npm run build`/`npm test`/porcelain 空；CI push 后双 job 绿（push 由主会话执行后回填 run 号）

- [ ] **Step 2: D8 T(n+1) 起草**——设计文档追加新 T 条目（模块 2 语义对照：无 `ready-to-show` 等价物→三路自定义、崩溃事件不可用→接线延后、无 maximize 推送→外部最大化按钮陈旧已接受、导航钉死/外链白名单等 `window.ts` 行为不在本批范围）+ 修订记录行 + 头行 T16 同步；**只追加，不改写既有条目**

- [ ] **Step 3: 勾选回填**——设计 §8 图标开放项关闭注记（引用 Task 1 提交号）、§7 模块 2 行勾选（逐项附证据：提交号/测试名）、本批 spec §6 DoD 逐项勾选 + 证据 + 修订行（含裁定 L1 注记：注册表终值 7）

- [ ] **Step 4: R3 人工确认清单交付**——汇总 Task 6 待确认项，交作者执行（**批次最终验收的阻塞项**）

- [ ] **Step 5: 终提交**：`chore(shell): 模块 2 批次收口——验收回填与 T(n+1) 起草（模块 2 T7）` → 主会话 push → CI 确认

---

## 完成定义（对照 spec §6 DoD 八项）

图标一条命令可重生成 + spike 回填（T1）；无边框断言 + 三按钮 + 自定义拖拽 + 零 core:window grep（T2/T6）；揭示三路单测 + 常数逐字（T3）；崩溃纯函数单测 + spike 证据（T4）；五命令四处同步 + 注册表 7 + ACL 负向（T5）；T(n+1) 起草（T7）；全链 + CI 双绿（各任务 + T7）；文档回填 + §7 七项过检（T7，R3 人工确认为最终验收阻塞项）。
