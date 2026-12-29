# 批次设计 · 模块 2 窗口与揭示（2026-12-28）

> 版本：v0.3（实施回填：§6 DoD 八项勾选 + 逐项证据 + 裁定 L1 注记）
> 修订记录：v0.3（实施回填：DoD 八项逐项勾选与证据、裁定 L1 注记「`SHELL_COMMANDS` 注册表终值 7」，2026-12-29）；v0.2（builder check 处置 + 作者三项裁定「按你的建议处理」2026-12-28）；v0.1（初稿）
> 状态：**已批准**（2026-12-28 作者「确认」→ 计划 → 执行）
> 依据：设计文档 §6 模块清单行 254（模块 2）+ T2 P0 决议（无边框形态定死）+ T5（参照老项目语义重写、零代码复用）+ N4（模块 2 独立批次）+ §8 开放项「图标资源 → 模块 2 前定」+ T13 硬规则①（横切地基只引用不改写）
> 作者前提（2026-12-28）：图标走路线 (b)——占位源图 + 脚本就位，正式源图后续替换

## 1. 意图与范围

模块 2「窗口与揭示」批次：落实 P0 无边框窗口形态（最小可用自绘按钮 + 拖拽区）、确定性揭示三路兜底、崩溃限次重载（语义部分交付，见 D3）、前置解决图标开放项。**解锁条件已满足**（加固批终审 Approved、硬顺序解除、`docs/开发规范.md` 已成文并作为本批动工规范）。

**语义参照口径（T5）**：老项目 `window.ts` 的语义可参照（三路兜底、限次、窗口域命令的**行为定义**），代码零复用、逐语义 Rust/Tauri 重写；实现者可读老项目源文件作语义参照，**新代码与文档不得出现老项目文件路径/引用**（沿开发规范反目标口径）。

## 2. 目标 / 非目标 / 反目标

- **目标**：① 图标开放项关闭（占位 + `npm run icon` 脚本 + 生成物入库）② 无边框窗口最小可用形态（含自定义拖拽）③ 揭示确定性（用户绝无「进程在但看不见窗口」状态）④ 崩溃限次**语义可测**（纯计数函数；接线按 D3 退路处置）⑤ 窗口域命令五件进契约体系。
- **非目标（本批不做，均记 T(n+1) 语义差异）**：**最大化状态事件推送（`maximize-state`）与事件地基（contract 事件类型/`mount_events`/事件 ACL/前端订阅）——留模块 11**（作者裁定 2026-12-28；外部最大化后按钮图标陈旧为已知接受差异，自家点击经命令返回值刷新不陈旧）；窗口状态持久化（模块 3）、托盘/单实例（6）、更新器（7）、标题栏 chrome 完整体与菜单栏平台重判（11）、bundle 启用/打包（T9 分阶段）、e2e（模块期 tauri-driver 后）、设置/页面流程（模块 4/10）。
- **反目标**：不改冻结决议（P0 无边框 = T2 已拍板，只落实现）；不动横切地基（错误四字段/命名映射/ACL 三件套只引用）；新代码与文档零老项目路径痕迹。

## 3. 约束

- 交付节奏 subagent-driven（既定）；每任务全链门禁 + 评审；批次完成 = 设计 §7 模块验收 7 项 + T13 硬规则②回填。
- 前端零直连 `@tauri-apps/api`/`__TAURI`（围栏红线）——**窗口域一切交互（含拖拽机制）走本仓命令体系**（contract + 三件套 + ACL + 生成绑定），`capabilities/default.toml` 保持**零 `core:window` 条目**（Q1 裁定：不用 `data-tauri-drag-region` 属性）。
- 新增命令受加固批红线全程看守（分布表/统一入口/三方一致/ACL 负向/依赖方向探针）。
- `rust-toolchain` 1.100.1、`--locked`、`deny.toml` 白名单照旧。

## 4. 方案与关键决策

| # | 决策 | 选择 | 理由/弃项 |
|---|---|---|---|
| D1 | 窗口创建形态 | **conf 声明式**（`tauri.conf.json` windows[0] 加 `visible:false`、`decorations:false`、min 960×640），Rust setup 钩子接揭示/崩溃接线 | 弃程序化 `WebviewWindowBuilder`：模块 3 状态持久化未到，声明式改动面最小、可静态断言（探针可读 conf） |
| D2 | 揭示三路语义（钉死，机制实现者选） | ① 前端首帧/就绪信号 ② 10s 超时（`REVEAL_TIMEOUT_MS=10_000`）③ 加载完成**或失败**——幂等汇聚、先到先显、余者 no-op；**加载失败也显示**（空白也比看不见强）；显示后 1s（`REVEAL_ASSERT_MS=1_000`）再断言可见性自愈 | Tauri 无现成 `ready-to-show`，路径①机制实现者定（前端就绪命令 vs 页面事件），语义三路与两常数不许改 |
| D3 | 崩溃限次重载（**语义部分交付**，Q2 处置） | **Spike 先行**（实证 tauri 2.13.1/wry 0.58.2 无渲染崩溃事件——builder check 已预查，大概率不可接线）→ 退路 (a)（作者裁定）：纯计数函数照交付并单测钉死语义（`CRASH_RELOAD_LIMIT=1`、非 clean-exit 才重载、延迟 1s），**接线延后**，差异记入 T(n+1)（「壳层崩溃事件不可用，待上游能力/看门狗方案，模块期再议」）；spike 证据（源码 grep 输出）入批次报告 | 弃 (b) 心跳看门狗（误报风险 + 复杂度）；弃 (c) 阻塞批次。**若 spike 意外发现可用事件 → 按原语义全量接线（更优，升级不降级）** |
| D4 | 窗口域命令归壳层（**Q4 已获作者批准 = 决议**） | 五命令归 `crates/shell-core`：`window_minimize` / `window_maximize`（toggle，返回 `{maximized}`）/ `window_close` / `window_is_maximized`（返回 `{maximized}`）/ `window_start_dragging`（D5 新增）；载荷类型进 `contract`，错误四字段；**`boundary_probe.rs` `SHELL_COMMANDS` 注册表 +5**，注释出处更新为本批 spec（注册表变更即本决议的落地） | 符合冻结归属表「系统能力（窗口/托盘/日志）→ shell-core」；探针「须过决议」已由作者 2026-12-28 签核满足；shell-core 内包装形态 `crate::invoke::invoke(`，src-tauri 三件套登记壳命令（同 `app_info` 先例）；弃归 `src-tauri`（与归属表相悖） |
| D5 | 自绘按钮 + 拖拽（**Q1 处置：全契约统一**） | 前端 `WindowControls` 最小可用（最小化/最大化/关闭三按钮）+ 标题栏区域 `onMouseDown` → `window_start_dragging`、`onDoubleClick` → `window_maximize`；React 组件 + vitest 断言 | 弃 `data-tauri-drag-region` 属性（底层 `plugin:window\|start_dragging` 需 `core:window:*` ACL 特赦，与 §3 零内建权限冲突）；自写约 20 行、双击语义用自家命令复刻；完整 chrome 样式/菜单入口留模块 11 |
| D6 | 图标（路线 b） | 占位源图**自绘几何 SVG**（1024×1024、双色几何、无外部素材/无文字依赖，放 `src-tauri/icon-source.svg`——icons 产物目录之外）+ `npm run icon` 脚本（`tauri icon`）+ 生成物入库 + `bundle.icon` 登记（`bundle.active` 保持 false，T9 不动） | 弃 (a) 等正式源图（阻塞批次）；弃 (c) 独立微批（§8 要求「模块 2 前定」，并入本批首任务即满足）。**Spike**：`tauri icon` 2.13 源格式支持（svg 不支持则退 PNG 1024，生成脚本封装差异） |
| D7 | 探针扩展 | 新增 conf 静态断言：`decorations:false` + `visible:false` 起步 + min 尺寸（B1 同款，红→绿）；命令五件由既有分布/统一入口/三方一致探针 + 注册表更新自动覆盖 | 不改既有探针规则，只扩断言面 |
| D8 | 语义差异记录模式（**Q5 处置**） | 任务 7 起草设计文档 **T(n+1) 追加条目**（模块 2 语义对照：无 `ready-to-show` 等价物、崩溃事件不可用接线延后、无 maximize 推送、导航钉死/外链白名单等 `window.ts` 行为不在本批范围的取舍）+ §7 勾选 + T16 头行同步 | 与 T14/T15/T16 批次内追加先例一致；追加与勾选属验收记录非改写；批次 spec 不承载冻结级语义台账 |

## 5. 任务切分（草案，计划阶段细化为 TDD 步骤）

| # | 任务 | 要点 |
|---|---|---|
| 1 | 图标开放项关闭 | Spike（tauri icon 源格式）→ 占位 SVG → `npm run icon` → 产物入库 + bundle.icon 登记 → 断言（产物存在 + conf 登记一致） |
| 2 | 窗口创建参数落定 | conf 加 `decorations:false`/`visible:false`/min 960×640 → D7 静态断言红→绿 |
| 3 | 确定性揭示三路兜底 | 三路幂等汇聚 + 1s 自愈断言；常数与语义按 D2；状态机抽纯函数单测（三路任意到达序 × 幂等 × 加载失败分支）；路径①机制在此任务定（若需就绪命令则同属 D4 归壳层口径） |
| 4 | 崩溃限次（语义 + spike） | Spike 源码实证（输出入报告）→ 计数纯函数单测（limit=1、clean-exit 不重载、延迟语义）→ 按 D3 退路：接线延后并出 T(n+1) 差异条目素材；**spike 若发现可用事件则升级为全量接线** |
| 5 | 窗口域命令五件（归 shell-core） | contract 类型 → shell-core 实现（`crate::invoke::invoke(` 形态）→ 三件套登记（build.rs/generate_handler/collect_commands 同 `app_info` 先例）→ capability → bindings 重生成入库 → **`SHELL_COMMANDS` 注册表 +5（D4 决议落地）** → tauri::test 单测 + ACL 负向 |
| 6 | 前端 WindowControls + 拖拽 | 三按钮组件（经 bindings 调用，最大化状态经命令返回值维护）+ mousedown 拖拽 + 双击最大化 + vitest + 首帧就绪信号（若 D2 路径①选前端命令则并此任务）；Windows 无边框观感人工确认（R3） |
| 7 | 批次收口 | §7 模块验收 7 项逐项 + **D8 的 T(n+1) 起草** + 设计文档 §8 图标开放项关闭注记 + 全链终验 + 回填（勾选 + 修订行 + T16 头行同步）+ CI |

## 6. 验收标准（DoD）

- [x] 图标：`npm run icon` 一条命令可重生成全套；占位源图与生成物入库；`bundle.icon` 登记；源格式 spike 结论回填 —— **证据（T1 `2970192`）**：spike 实跑 `npx tauri icon` 支持 SVG 源（EXIT=0 全套产物，PNG 1024 退路未触发）；`npm run icon` 一条命令重生成 52 文件（两次重跑 `Get-FileHash` 逐文件一致）；`bundle.icon` 五项登记（`active` 仍 false）；探针 `icon_artifacts_registered` RED→GREEN（T1 报告 §2–3）
- [x] 无边框：`decorations:false` 静态断言绿；自绘三按钮可用（最小化/最大化切换/关闭）；**自定义拖拽可拖动窗口、双击拖拽区触发最大化**；capability 零 `core:window` 条目（grep 自证） —— **证据（T2 `4338040` + T6 `ffb84f5` + fix `691247a`）**：`boundary_probe::window_shape_is_frameless` RED→GREEN（四字段断言 + 三例篡改自证）；`WindowControls.test.ts`：`maximized_state_flips_from_command_return`、`controls_render_smoke`（`npm test` 5 files/18 tests 绿）；`git grep "core:" -- src-tauri/capabilities/` 零命中（EXIT=1）；围栏 `probes.test.ts` 5 断言绿。**⚠ 拖拽/双击/观感的真机面 = R3 人工确认 5 项未执行，阻塞批次最终验收（T6 报告 §6，交项目负责人）**
- [x] 揭示：三路语义单测全绿（含加载失败仍显示、幂等、自愈断言）；常数与 D2 逐字一致 —— **证据（T3 `957aa5c`）**：`reveal::reveal_tests::{first_of_three_paths_wins_and_others_noop`（6 排列全穷举）、`load_failure_still_reveals`、`self_heal_assert_schedules_once`}` 全绿；`REVEAL_TIMEOUT_MS=10_000`、`REVEAL_ASSERT_MS=1_000` 名与值逐字；三路接线（double-rAF 就绪命令 / setup 超时线程 / `on_page_load` Finished）+ 1s 自愈断言
- [x] 崩溃限次：**纯计数函数语义单测绿（limit=1、clean-exit 不重载）**；spike 证据入报告；接线状态（延后/意外升级）按 D3 记录 —— **证据（T4 `229e6c5`）**：`crash_guard_tests::{non_clean_exit_under_limit_reloads, limit_one_blocks_second, clean_exit_never_reloads}` 绿；spike 三级 grep 输出与可用性裁定入 T4 报告 §1（Windows 无可用壳层崩溃事件）；接线状态 = **延后（D3 退路 (a)，未升级）**，差异已入设计文档 T17
- [x] 命令五件：contract/三件套/ACL/bindings 四处同步且探针全绿；`SHELL_COMMANDS` 注册表 = 5；ACL 负向断言覆盖新命令 —— **证据（T5 `3f4c207` + fix `f192659`）**：build.rs/capability/collect 各 8 项、bindings +5 命令入口 + `MaximizedState` 类型入库（`bindings_match_generated_output` 绿）；探针 `three_way_manifest_consistency`（断言 3b 八命令三面扩面，真实红实证）、`command_macro_distribution_matches_table`、`command_bodies_route_through_unified_entry`、`crate_dependency_direction_holds` 绿；ACL 负向 `window_command_unauthorized_window_is_rejected` 绿。**裁定 L1**：`SHELL_COMMANDS` 注册表终值 **7** = `app_info` + `window_ready` + D4 五件（`window_minimize`/`window_maximize`/`window_close`/`window_is_maximized`/`window_start_dragging`）——本 DoD 与 spec D4 的「+5/=5」按 **D4 五命令**读，`window_ready` 属 T3 依 **R4** 授权的就绪类命令、不计入该 +5 面；登记面实读 7（`boundary_probe.rs:222`，注释已注明裁定 L1）
- [x] 语义差异：D8 的 T(n+1) 条目起草完成（待作者验收时并入设计文档） —— **证据（T7）**：设计文档 **T17「模块 2 语义对照与差异台账」**起草完成并随本批收口提交追加入库（编号接现有最大 T16 顺延；四条差异 = 无 `ready-to-show` 等价物→三路自定义揭示、崩溃事件不可用→接线延后纯函数已交付、无 maximize 推送→外部最大化按钮陈旧已接受、导航钉死/外链白名单/CSP 注入等 `window.ts` 行为不在本批范围）
- [x] 全链门禁：fmt/clippy/`cargo test --locked`/`cargo build --locked`/npm build/npm test/porcelain 空；CI 双 job 绿 —— **证据（T7 终验，workdir `tauri-shell-bench`，`$LASTEXITCODE` 直读）**：`cargo fmt --all -- --check`=0、`cargo clippy --locked --all-targets -- -D warnings`=0、`cargo test --locked`=0（**45 passed / 0 failed**：contract 8 + shell-core 11 + src-tauri 26）、`cargo build --locked`=0、`npm ci`=0、`npm run build`=0（tsc + vite 21 modules）、`npm test`=0（5 files / **18** tests）、`git status --porcelain`=空；**CI run #30（`691247a`，run id 52434715751，push 触发）= completed / success，双 job 全绿**：`licenses` success（02:39:15→02:40:13Z）、`windows (windows-latest)` success（02:39:11→02:44:10Z）
- [x] 文档回填：本 spec §6 勾选 + 修订行 + T16 头行同步；设计文档 §8 图标开放项**关闭注记**（勾选属验收记录，正文不改）；§7 模块验收 7 项逐项过检（验收人 = 项目负责人） —— **证据（T7 提交）**：本 spec v0.3（八项勾选 + 修订记录加行 + 版本头同步 T16 规则）；设计文档四类改动 = ① §8 关闭注记（引 `2970192`）② 模块清单行 2 勾选与逐项证据（其余行零改动）③ T17 追加 ④ v0.11 修订行 + 头行同步（T16）；设计 §7 验收 checklist 自动化七项证据齐备，**最终验收人 = 项目负责人，R3 人工确认 5 项为阻塞项**

## 7. 风险与注释

- **R1**：崩溃事件不可用已由 builder check 预证实（tauri/wry 源码无对应 API）→ D3 退路为主路径，spike 仅确认；意外可用则升级接线
- **R2**：`tauri icon` 对 svg 源的支持未知 → 任务 1 spike，退路 PNG 已在 D6
- **R3**：无边框 + 自绘按钮 + 自定义拖拽在 Windows 的实际观感（阴影/圆角/拖拽热区/双击判定）需人工确认一次 → 任务 6 验收含人工确认项，自动化只断言命令接线与组件行为
- **R4**：揭示路径①若走前端命令，会新增就绪类命令——归任务 3 或 6 由计划定，一切命令（含就绪）同受 D4 归壳层口径与探针网约束
- **R5**：外部最大化后按钮图标陈旧（Q3 裁定接受的差异）——T(n+1) 记录 + R3 人工确认时知悉，不视为缺陷
