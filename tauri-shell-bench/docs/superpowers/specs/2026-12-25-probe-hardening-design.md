# 批次设计 · 探针/测试加固批（2026-12-25）

> 版本：v0.3（实施回填；头行随修订记录行同步——设计文档 T16 规则）
> 修订记录：v0.3（实施回填：Task 4 对 §6 验收清单逐项打勾补证据 + C4 实情注记，依赖归位提交 `f60c524`）；v0.2（评审一轮：F1–F3 修法重写、L1–L5 采纳、D2 扩展、附录 A 分诊台账入仓）
> 状态：**待评审**（评审通过 → 实施计划 → 执行）
> 依据：整支终审 deferred 分诊（权威版）+ 各任务评审 Minor 记录 + 冻结文档（设计文档 v0.10 / spec v0.7）
> 硬顺序声明：**本批过审合并前，模块 2 不得新增任何命令**（终审分诊原文：T10-1 须先于命令 proliferation）

## 1. 意图与范围

整支终审分诊中归属**探针/测试补强**的条目，加上终审建议随模块期首个 Rust 任务执行的 M1/M2 与控制器另行裁定入模块期的 M6——**本批纳入 13 个条目、15 个修法行**（其中 T10-1 拆为 A1/A2/A3 三行，C 组含 C6=M6）。统一入口探针当前存在三条可规避路径（最高优先）、配置与跨语言漂移缺静态防线、若干断言强度不足。本批不新增任何功能、不改任何冻结决议，纯加固。（来源明细见文末**附录 A**。）

**纳入（A/B/C/D 四组，15 修法行）**：见 §2–§5。

**明确排除（防范围蔓延）**：
- T12 扩平台批（T3-2/T3-3 POSIX 可移植、T4-3 平台 fallback、cssparser/selectors 复审）→ 扩平台时
- T7-1 全局 BigInt cast → 触发器 = 下次 contract 合法变更（改 per-field 后撤开关）
- T8-3 Promise.all catch 渲染错位 → 归模块 10 错误边界批
- T2-5 npm 运行时许可证门 → 触发器 = 前端依赖显著增长
- 已关闭项（逐行 ID 见附录 A：T2-1/T2-2/T2-4/T3-4/T4-1/T4-2/T5-1/T5-2/T6-2/T7-2/T7-4/T8-4/T9-1/T9-2/T10-5）与已修项（M4/M5/M7）
- **挂账（终审提点、本批不纳入——L5）**：W3 断言⑤ 双跑证据的留痕格式/存档位置；W5 README `permissions/` 行注"构建产物不入库"补注

## 2. A 组：统一入口探针加固（T10-1，最高优先）

现状与修法（均在 `src-tauri/src/boundary_probe.rs`）：

| # | 规避路径（现状） | 修法 |
|---|---|---|
| A1 | 命令宏匹配用精确串 `#[tauri::command]`——**带参形态 `#[tauri::command(rename_all = "...")]` 完全不可见**，契约层/前端放一个带参命令即可逃过分布表 | **行首锚定**：`text[..].trim_start().starts_with("#[tauri::command")`——注释行 trim 后以 `//`/`///`/`//!` 开头天然排除，裸形态与带参形态均命中；**三处同步改**（`is_command_marker` / `has_command_marker` / `command_fns` 的 `match_indices`），**不得保留任何依赖闭合符 `]`+换行的旧排除逻辑**（否则带参形态被自己刚启用的规则再拒一次，等于没修） |
| A2 | `cmd.region.contains("invoke(")` 子串匹配——`my_invoke(`/`do_invoke(` 满足；use 后调用分支按文件级 `use` 行放行，本地影子 `invoke` 可蒙混 | **方案①（裁定采纳）：删除 use 兜底**——命令体强制全限定路径：src-tauri 侧必须 `shellbench_shell_core::invoke(`、shell-core 侧必须 `crate::invoke::invoke(`（**现有调用点本批一并改全限定**），探针只认这两种精确串；词边界/子串兜底一律移除——影子名路径彻底关闭 |
| A3 | `dep_names` 只认三个精确段名——`[target.'cfg(...).dependencies]` 整段落入"段外忽略"，契约层用 target 段加 `tauri` 依赖可逃过 allowlist | 段名解析改为**段名以 `dependencies` 结尾即视为依赖段**——三形态全覆盖：裸 `dependencies` / `*-dependencies`（dev、build）/ `*.dependencies`（target 段）；**验收显式加"dev/build 段不得回归"**（按 `.dependencies` 字面实现会让 dev/build 重新落回忽略，比现状更松——回归即红） |

**验收（每条配诱导违规证据）**：三个规避形态各构造一次（临时构造输入或仓外临时文件）→ 新规则必须红 → 还原后全绿。诱导证据粘贴进实施报告。

## 3. B 组：探针补强

| # | 项 | 修法 |
|---|---|---|
| B1 | T6-3：探针未静态断言窗口 label（配置漂移会迟到 Task 8/9 才红） | `boundary_probe`（或 `probes.rs`）读 `src-tauri/tauri.conf.json`，断言 `app.windows` 存在 `label == "main"` 的窗口 |
| B2 | T9-3：Rust 侧特征段为 errors.ts 手工镜像，无自动防漂移 | 探针读 `src/lib/errors.ts` 提取三个特征段常量（`Permissions associated with this command` / `not allowed on window` / `Command not found`），与 Rust 侧（acl_tests 常量 + spec §2.2 固定串）**三方比对**——任一漂移即红 |
| B3 | T6-1：`permission_refs` 手写解析的隐含假设未声明（**L4 实证修正：支持多行数组**——按字符找 `[...]` 不按行，原spec"单行数组"口径不准） | 函数注释写准**两条真实假设**：① 值为无转义引号的简单字符串 ② 首个 `permissions=` 形态即真键（description 内嵌同形文本会误命中）——附违反时的失败形态（断言③红即暴露） |
| B4 | T7-3：%TEMP% 临时产物不清理 | 漂移测试两分支末尾 `let _ = std::fs::remove_file(&tmp);` |

## 4. C 组：测试卫生（断言强度）

| # | 项 | 修法 |
|---|---|---|
| C1 | T8-1：围栏③ `includes('fail: true')` 空白敏感 | 改正则 `/fail\s*:\s*true/`（`fail:true`、`fail  :  true` 变体一并拦截） |
| C2 | T8-2：截断断言 `<=400`（截到 0 也过） | 改 `toBe(400)` 精确值 |
| C3 | T8-5：`format.test` `toContain('windows')/'false'` 弱断言；样本 os 串不合 spec §3 格式 | 改带标签精确子串（如 `platform: windows`、`packaged: false`）；样本 os 改为 `Windows_NT x64 <release>` 格式 |
| C4 | T3-1：`from_shell` 仅键集断言，四字段**值**透传无断言 | 补值断言：`code`/`message`/`traceId`/`retryable` 与构造输入逐一相等（traceId 形态除外，断 len/hex） |
| C5 | T2-3：vitest include 仅 `*.test.ts`——模块 2 引入 `.tsx` 组件测试将被**静默跳过** | `vite.config.ts` include 扩为 `src/**/*.test.{ts,tsx}`，加一条 `.test.tsx` 冒烟用例证明其被执行；**同步改围栏（L2）**：`probes.test.ts` 的测试文件排除从 `endsWith('.test.ts')` 扩为 `.test.{ts,tsx}`（否则新 `.tsx` 测试被当生产源扫描 → 未来误红） |
| C6 | M6：normalizeError 透传含额外键时原样透传（当前构造性不可达，控制器裁定入本批作防御纵深） | 四键齐对象改为**防御性 pick 四字段**（`{code: e.code, message: e.message, traceId: e.traceId, retryable: e.retryable}` 逐字段取），多余键丢弃——"出端恒四字段"由归一化层自证；既有透传/陷阱测试保持绿 |

## 5. D 组：依赖卫生（dev-deps 归位）

| # | 项 | 修法 |
|---|---|---|
| D1 | M1：`tauri` 的 `test` feature 挂在 `[dependencies]`（release 分发面编进 mock runtime 代码） | 两处（shell-core、src-tauri）改为：`[dependencies]` 保留 `tauri`（无 test feature）+ `[dev-dependencies]` 加 `tauri = { version = "2.13.1", features = ["test"] }`。**逃生口**：若 cargo 双段/测试编译/工作区 feature 统一导致问题 → 回滚并在报告记录实测原因（不硬闯） |
| D2 | M2：src-tauri 的 `serde_json` 仅测试用却在 `[dependencies]` | 移 `[dev-dependencies]`（版本逐字不变）；同 D1 逃生口。**扩展实验（评审附注）**：src-tauri 的 `serde` 源码面同样零直接引用（可能被 `#[tauri::command]` 宏展开按 `::serde::` 绝对路径引用）——同逃生口做一次移除实验，编译红即回滚并把实测原因记进报告 |

## 6. 验收标准

- [x] A 组三规避路径各有**诱导违规 → 红**证据，还原后全绿
  - 证据：Task 1 提交 `59012e6`——三诱导测试 RED 实证（panic 行号 416/453/467 与断言逐一吻合），还原后 29 绿；评审 Approved（`review-75a2526..59012e6`）
- [x] B/C/D 每项修改后既有测试零回归；新增断言（B1/B2/C4/C5）有 RED→GREEN 证据
  - 证据：B1/B2 = Task 2 `b019111` + 修复 `3840703`/`f7bfec5`（RED = 编译红 E0425，GREEN 33 绿）；C5×3 + C6 = Task 3 `5948953`（RED 实证：include 侧/围栏侧/收集守卫 + cause 五键）；D1/D2 = `f60c524`（33 绿零回归，两逃生口均未触发）；既有零回归 = 33 Rust 绿 + 16 vitest 绿逐名对照（Task 3 评审 Approved）
  - **C4 实情注记（Task 3 评审 Important 1，必须留痕）**：C1-C3/C4 实测首跑绿=纯强度补强，RED 由 C5×3+C6 承担，详见 task-3-report 裁定①——C4 值断言在正确实现下结构上不可能红，不为凑 RED 破坏实现（评审已裁定接受实测；本行仅追加注记，验收行原文字未改）
- [x] 全链门禁：`cargo fmt --check` / `clippy --locked --all-targets -D warnings` / `cargo test --locked` / `npm run build` / `npm test` / `git status --porcelain` 空
  - 证据：Task 4 Step 3 实测（`f60c524` 前）：fmt exit 0 / clippy `-D warnings` exit 0 / cargo test 33（7+3+23）/ cargo build --locked exit 0 / npm ci exit 0 / npm run build exit 0 / npm test 16（4 文件）/ porcelain 仅含 3 个预期交付文件、提交后空
- [x] CI 推送后双 job 绿
  - 证据：run #25（`f60c524`）`licenses` + `windows (windows-latest)` 双 job success；run #24（`31727d3`）success（https://github.com/xzh-net/rust-demo/actions/runs/52094096351）
- [x] 无任何冻结文档改动（本批零决议变更；若执行中发现规格问题 → 停，按 T(n+1)/预留条款走裁决，不就地改）
  - 证据：Task 1/2/3 评审裁定⑥逐一核验（`git show --name-only` 零触碰冻结文档）；Task 4 仅动本 spec 的勾选/行追加/注记与版本头（Step 5 明许范围）+ 两 `Cargo.toml`/`Cargo.lock`（D1/D2）
- [x] 实施报告粘贴 RED 实际输出（流程规则）
  - 证据：task-1-report（三诱导 panic 行号 416/453/467）、task-2-report（编译红 E0425）、task-3-report（C5 三处 + C6 cause 五键 RED）逐份粘贴实际输出

## 7. 风险与注意

- A 组是**红线强度变更**：改匹配规则可能让现有绿测试变红（说明原断言比想象松）——红了即发现，按发现处理，不许为绿而放宽
- D1 的 feature 拆分是本批唯一可能需要回滚的项（逃生口已备）
- 本批不含任何新功能；模块 2 批次设计可在本批评审期间并行起草，但**其实施依赖本批合并**

---

## 附录 A：整支终审 deferred 分诊（权威入仓版）

> 来源：整支终审（2026-12-24）对账本全部 `Minor deferred` 行的分诊。原账本为计划工作区文件（已按 final-review 规则删除），**本附录为其仓内权威副本**——本批与后续批次的范围划分以此为准（L3：解决台账不在仓内、数字不可核验的问题）。
> 计数说明：终审汇总行（合并前 3 / 模块期 14 / 永久关闭 12）与其逐行表存在 ±2 笔误，**以逐行 ID 清单为准**。

**合并前修（6，已全部完成于终审修复波 `d2f57ac` / `fa2699c`）**：I1(=T10-4) README 交付态刷新、I2(=T10-2) deny 例外钉版、M3 lib.rs 措辞、M4 deny 注释引 T16、M5 计划快照注记、M7(=T10-3) 生成物 rationale

**本批（探针/测试补强，13 条目 → 15 修法行）**：T2-3、T3-1、T6-1、T6-3、T7-3、T8-1、T8-2、T8-5、T9-3、T10-1 + M1、M2（终审指定随模块期首个 Rust 任务）+ M6（控制器裁定，= C6）

**T12 扩平台批**：T3-2、T3-3、T4-3；触发器项：T7-1（下次 contract 合法变更时改 per-field 并撤全局 cast 开关）、T2-5（前端依赖显著增长时加 npm 许可证门）

**归模块 10 批**：T8-3（Promise.all catch 把 ping 错误渲进 appInfo 槽——错误边界接管）

**永久关闭（逐行 15 项）**：T2-1、T2-2、T2-4、T3-4、T4-1、T4-2、T5-1、T5-2、T6-2、T7-2、T7-4、T8-4、T9-1、T9-2、T10-5

**终审修复波已修（不入任何批次）**：M3、M4、M5、M7（见上"合并前修"）
