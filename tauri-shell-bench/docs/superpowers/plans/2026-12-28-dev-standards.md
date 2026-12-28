# 开发规范成文 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 成文 `docs/开发规范.md`（T13 三层文档体系第二层，竖井后成文项），九章自包含、按本仓干活顺序组织，作为模块 2 起所有批次的动工规范。

**Architecture:** 纯文档交付，唯一改动 = 新建一个文件。内容 100% 来自本仓已交付实体与冻结决议（引用编号不复制原文）；设计文档 §5 章节表是内容骨架；实现者**不读任何仓外参考源**——本计划已携带全部内容决策。

**Tech Stack:** Markdown / 中文 / git（约定式提交）

**Spec:** `docs/superpowers/specs/2026-12-28-dev-standards-design.md`（**v0.1 已批准，方案 B**）——执行者须同读，§2 反目标三条与 §5 章节表是本计划的权威输入。

## Global Constraints

- **反目标三条（违反即交付失败）**：① 仅本次翻译可用，成文后与参考源零关联；② 新文档零痕迹——不出现任何指向参考源的路径/链接/文件名/仓库名/「见 xxx」式指引，也不出现「上游/老项目/参考源」类暗示性措辞，完全自包含；③ 不改任何既有文件（README/设计文档/两 spec 原样）。
- **单文件交付**：只新建 `tauri-shell-bench/docs/开发规范.md`；`git status --porcelain` 收尾仅含预期文件。
- **长度 120–180 行**（信息密度优先）；语言中文。
- **引用不复制**：与冻结文档重叠处写决议编号（T8/T13/T16/竖井 spec §x），不复制原文，防双源漂移。
- **只描述已交付实体**：未建模块的流程只能以「待模块 N 后回填」占位出现（§5 第 9 章），不得写成现状。
- **常见坑只收已实测条目**（§5 第 8 章给定的 8 条），不写推测性告诫；零 Electron 专属坑。
- 提交信息中文无 BOM（write 工具写消息文件 + `git commit -F`）；约定式前缀 `docs(shell):`。
- 内容事实以当次实跑命令核对（门禁命令逐条实跑），文档不硬编码测试数量（数量随模块漂移）。

## Review Focus

（spec 隐含但文档任务无测试覆盖的失败模式，逐条钉到任务步骤）

1. **文档描述不存在的实体**（把未建模块写成现状、或混入 Electron 语境内容）→ Task 1 Step 4 占位与语境自查。
2. **双源漂移**（复制冻结决议原文而非引用编号）→ Task 1 Step 5 溯源核对。
3. **零痕迹漏网**（隐性指向：仓库特有路径措辞、外链、暗示性称谓）→ Task 2 Step 1 grep 自证（模式见步骤）。
4. **门禁/流程命令与实仓不符**（开发者照做即失败）→ Task 2 Step 2 命令逐条实跑。
5. **行数越界或占位缺失**（9 章缺章、超 180 行）→ Task 2 Step 3 结构核验。

---

### Task 1: 成文——九章草稿 + 溯源核对

**Files:**
- Create: `tauri-shell-bench/docs/开发规范.md`

**Interfaces:**
- Consumes: spec §5 章节表（九章要点与来源层）、spec §2 反目标、设计给定的常见坑 8 条与占位 3 条
- Produces: `docs/开发规范.md` 全文（Task 2 的验收对象）

- [x] **Step 1: 按 spec §5 写九章全文**（`docs/开发规范.md`，新建）

每章内容决策（实现者据此写正文，措辞自定）：

1. **目录与边界**：workspace 四块允许/禁止表——`crates/contract`（纯契约类型/错误出口，零 I/O）、`crates/shell-core`（壳核心 invoke + 壳命令，零业务）、`src-tauri`（业务唯一接线处，三件套唯一收集点）、`src/`（前端，只经 `src/generated/bindings.ts` 调用，禁直连 `@tauri-apps/api`/`__TAURI`）；守护机制四道：boundary_probe（crate 方向/命令宏分布/统一入口）、ACL 运行时负向、前端围栏 `probes.test.ts`、`cargo deny`。
2. **命名与标识**：引 T8——产品名 ShellBench、包名 `tauri-shell-bench`/`shellbench-contract`/`shellbench-shell-core`、appId `com.shellbench.app`、前缀 `shellbench:`/`SHELLBENCH_*`、Rust lib 名 = cargo 默认下划线化；文件命名约定（本仓现状：`kebab-case` 源文件、`snake_case` Rust）。
3. **语言与代码规范**：Rust——`rust-toolchain.toml` 锁 1.100.1、`cargo fmt`/`clippy --locked --all-targets -- -D warnings`、一律 `--locked`；TS——`tsconfig` strict 口径、`src/generated/` 生成物手不改（漂移门守护）。
4. **契约与命令开发流程**（模块 2 要走的路，写实）：新命令五步——① `crates/contract` 加载荷/错误四字段类型 ② `src-tauri/build.rs` AppManifest 登记（ACL permissions 自动生成）③ `commands/mod.rs` 实现并全限定走 `shellbench_shell_core::invoke(` ④ `generate_handler!` + `collect_commands!` 三件套同步（漏一步 = 三方一致性探针红，这是预期防线不是要绕的问题）⑤ capability `default.toml` 按命令授权 + specta 生成物重生成入库；横切地基（错误结构/命名映射/ACL 三件套）只引用不改写（T13 硬规则①，改写 = T(n+1)）。
5. **状态与数据流**：Rust 侧权威、前端经生成绑定镜像跟随；统一入口 `invoke`；错误四字段（code/message/retryable/traceId）透传，前端 `normalizeError` 归一化；引竖井 spec §2/§5，不复制。
6. **测试与门禁**：分层表——contract/shell-core 单测、src-tauri 单测 + 探针族（三方一致/边界/漂移/围栏）、vitest（`npm test`）、e2e 待模块期；全链门禁命令块（fmt → clippy → `cargo test --locked` → `npm run build` → `npm test` → `git status --porcelain` 空）；规则：RED 实证粘贴实际输出、诱导违规合成构造零入仓、现有绿变红 = 补强度不放宽（spec §7）。
7. **Git 提交与文档工作流**：约定式前缀表（feat/fix/test/chore/docs + scope）、一提交一事、中文无 BOM 消息文件、push 失败重试 ≤2 后本地注明；文档三层分工（设计文档 = 冻结决议 T(n+1)、批次 spec/plan = 动工前评审、本规范 = 工程惯例）；批次完成 = 全链绿 + 评审 Approved + 验收回填（T13 硬规则②）。
8. **常见坑（本仓实测，8 条）**：① 精确工具链安装走官方源（镜像源缺 rust-1.100.1 包，竖井 spec §8.1 实测）② GBK 控制台下 PowerShell 包装 cargo/rustc stderr 假报退出码——一律 `$LASTEXITCODE` 直读 ③ `Out-File`/管道文本编码坑（UTF-8 无 BOM 用 write 工具或 `[IO.File]::WriteAllText`）④ 仓内 LF + `core.autocrlf=true` 的 CRLF 警告为既有状态、提交内容按规范归一 ⑤ `REGENERATE_BINDINGS=1` 下漂移测试并发写回与 stat 竞态（写回者唯一 + 隔离目标断言）⑥ `bindings.ts` 对 `demo_ping` 的 `///` 文档逐字节敏感——改命令文档注释必查生成物 ⑦ 移动端/交叉编译不适用，但 `cargo` 双段 feature 合并行为需实测（T15/D 组逃生口先例）⑧ 测试与 `%TEMP%` 产物用 pid+nonce 唯一 tag，禁共享真实路径断言。
9. **待回填条目**：三行占位——设置开发流程 → 模块 4 后回填；业务页面接入流程 → 模块 10 后回填；e2e 实操（tauri-driver）→ 模块期后回填。格式仿 README「尚未创建」标注。

- [x] **Step 2: 每章事实核对**（写完即核，命令实跑）

Run（逐条，均在 `tauri-shell-bench` 下）：`cargo fmt --check`、`cargo clippy --locked --all-targets -- -D warnings`、`cargo test --locked`、`npm test`、`npm run build`
Expected: 全绿——文档引用的门禁命令与实仓行为一致；若某命令文档写法与实跑不符，以实跑修正文档。

- [x] **Step 3: 自查清单**（写后通读）

Expected 输出（自查记录进报告）：① 九章齐全 ② 无任何段落描述未建模块为现状 ③ 零 Electron 语境词（`ipcMain`/`preload`/`asar`/`vite` 开发流等）④ 决议处均为编号引用 ⑤ 行数在 120–180。

- [x] **Step 4: 提交**（`eece541` + fix `3673307`）

```bash
git add tauri-shell-bench/docs/开发规范.md
git commit -F <无BOM消息文件>   # docs(shell): 开发规范成文（T13 竖井后项，九章自包含）
```
（不 push——Task 2 验收后主会话推）

---

### Task 2: 验收——零痕迹自证 + 结构核验 + 门禁

**Files:**
- Modify: 无（只读验收；发现问题回 Task 1 修）
- Test: grep 自证命令组（本任务即验收测试）

**Interfaces:**
- Consumes: Task 1 的 `docs/开发规范.md` 与提交
- Produces: 验收证据（报告）；通过后主会话派评审

- [x] **Step 1: 零痕迹 grep 自证（反目标②，红→修→绿）**——零命中（EXIT=1）

Run（在仓根，模式逐个）：
```
grep -nE "electron-shell-bench|node-demo|xuzhihao|D:\\\\|http://|https://|上游|老项目|参考源" tauri-shell-bench/docs/开发规范.md
```
Expected: **零命中**（退出码 1）。命中即为痕迹泄漏 → 回 Task 1 改写该处 → 重跑至零。
（注意：模式是白名单式全禁——文档内不得有任何 URL、绝对路径与暗示性称谓。）

- [x] **Step 2: 门禁命令逐条实跑（Review Focus 4）**——8 项全绿；第 6 章命令块回改补 `cargo build --locked`（`286d21f`）

Run: 全链 = `cargo fmt --check` → `cargo clippy --locked --all-targets -- -D warnings` → `cargo test --locked` → `cargo build --locked` → `npm run build` → `npm test` → `git status --porcelain`
Expected: 全绿、porcelain 仅含未推的预期提交（收尾空）；文档第 6 章命令块与实跑逐字一致。

- [x] **Step 3: 结构核验（Review Focus 1/5）**——121 行 / 恰 9 章 / 三占位在位

Run: `wc -l tauri-shell-bench/docs/开发规范.md`；逐章标题 grep `^## `
Expected: 行数 120–180；`## ` 标题恰 9 个；第 9 章含三条「待模块 N 后回填」占位。

- [x] **Step 4: 报告 + push**——报告已写；push 网络故障重试上限用尽，按规则注明交回主会话（ahead 4，网络恢复即推）

验收报告写 `D:\xuzhihao\rust-demo\.superpowers\sdd\2026-12-28-dev-standards\task-2-report.md`（含 Step 1-3 实际输出、行数、grep 命中记录）。
Run: `git push origin main`（失败重试 ≤2 后注明交回主会话）
Expected: push 成功或按规则注明；随后主会话派发文档评审（fresh reviewer 按 spec §6 验收五项核）。

---

## 完成定义（对照 spec §6）

① 反目标三条 grep 自证零痕迹（Task 2 Step 1）；② 每节可溯源本仓文件/决议编号（Task 1 Step 3 自查 + 评审核）；③ 未建模块仅占位（Task 2 Step 3）；④ 全链门禁绿 + porcelain 收尾空（Task 2 Step 2）；⑤ 评审通过（主会话派发，独立于本计划两任务）。
