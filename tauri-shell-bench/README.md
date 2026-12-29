# tauri-shell-bench

**业务无关的通用 Tauri 桌面应用壳**——把"每个桌面项目都要重做一遍"的部分（三层契约、进程通信、安全基线、边界守护、窗口与揭示）做成一个可整目录移植的底座，为 AI 智能体等业务扩展提供基础。

附带的演示业务命令（`demo_ping`）只有占位语义，用于证明壳的全链路是通的。

与作者本地的 Electron 项目 `electron-shell-bench` 同构（该仓库不随本项目发布）：同一套壳工程方法论，用 Rust/Tauri 表述；代码零复用、语义反移植——[`docs/设计文档.md`](./docs/设计文档.md) **自包含**，无需上游仓库即可实施。

> **新会话 / 新成员入口**：先读 [`docs/设计文档.md`](./docs/设计文档.md)——总体设计、冻结决议与当前状态（**当前版本见文档头行**）；动手前再读 [`docs/开发规范.md`](./docs/开发规范.md)——目录边界、命名、命令流程、测试门禁与实测常见坑。

**当前阶段**：竖井、探针/测试加固批、开发规范、模块 2（窗口与揭示，待真机人工确认后收口）已交付；模块 3+（窗口状态持久化、设置、托盘、更新器等，见设计文档 §6 模块清单）与 `docs/架构与移植指南.md` 成文待启动。

## 特性

- **三层契约、单向依赖**：`crates/contract`（载荷类型 + 错误四字段）← `crates/shell-core`（统一入口 `invoke` + 壳命令）← `src-tauri`（业务接线，业务只在此出现）——方向由边界探针守护，contract 零框架依赖
- **命令三件套**：`build.rs` AppManifest（ACL 权限自动生成）↔ `generate_handler!` ↔ `collect_commands!` 唯一收集点，三方一致性探针对全部 8 命令 × 三面逐一对齐，缺一即红
- **错误归一化**：错误四字段（`code`/`message`/`retryable`/`traceId`）双侧贯通，前端 `normalizeError` 统一归一，后端故障经统一入口脱敏
- **ACL 按命令授权**：capability 逐命令授权 + 运行时负向断言（未授权窗口/未注册命令/四字段载荷逐一验）
- **探针族守护**：边界探针（crate 方向 / 命令宏分布 / 统一入口 / 依赖段）、绑定漂移门（`REGENERATE_BINDINGS=1` 显式写回，默认只读比对）、前端围栏（禁直连 Tauri API，只经生成绑定）
- **代码生成替代手写**：`tauri-specta` 生成 TS 客户端入库，漂移测试守护生成物与代码一致
- **窗口与揭示（模块 2）**：默认无边框 + 自绘三按钮 + 自定义拖拽（零 `core:window` 权限）；确定性揭示三路兜底（就绪/10s 超时/加载完成，幂等汇聚 + 自愈断言）；崩溃限次重载语义（纯函数已钉死，接线延后——壳层事件不可用，待 Tauri 侧能力）
- **图标一条命令**：`npm run icon` 从占位源图重生成全套图标（生成确定性已验证）
- **准入与 CI**：`cargo deny` 许可证白名单守门（GPL/AGPL/MPL 禁令见 T14/T15）；CI 全链（Node 钉版、生成物漂移、worktree 干净、deny，Windows-only）
- **工程规范成文**：[`docs/开发规范.md`](./docs/开发规范.md)——目录边界、命名、命令五步流程、测试与门禁、Git 与文档工作流、实测常见坑

## 快速开始

**前置**：Rust 1.100.1（`rust-toolchain.toml` 自动锁定，含 rustfmt/clippy）、Node 22 / npm 10（`package.json` engines 锁定）。克隆后在本目录执行：

```bash
npm ci                  # 安装前端依赖（lockfile 锁定）
npm run tauri dev       # 启动开发模式（Vite dev server + Tauri 窗口）
npm run build           # tsc --noEmit 类型检查 + vite 构建
npm test                # vitest 前端单测 + 围栏探针
cargo test --locked     # Rust 单测 + 探针族（边界/三方一致/漂移）
cargo build --locked    # 生产编译面
npm run icon            # 从 src-tauri/icon-source.svg 重新生成全套图标
```

**提交前全链门禁**（逐条执行，退出码为准）：

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
npm run build
npm test
git status --porcelain   # 必须为空
```

## 目录结构

```
tauri-shell-bench/
├── README.md                  # 本文件
├── Cargo.toml                 # cargo workspace 根（壳边界第一道守护在此声明）
├── Cargo.lock                 # 依赖锁定（本地/CI 一律 `--locked`）
├── rust-toolchain.toml        # 工具链锁定 1.100.1（含 rustfmt/clippy）
├── deny.toml                  # 许可证准入白名单 + MPL 逐 crate 例外（cargo-deny 守门，T9/T14/T15）
├── package.json               # 前端工具链（engines + packageManager 已锁）
├── index.html / tsconfig.json / vite.config.ts  # 前端入口与构建配置
├── .gitignore / .gitattributes
├── docs/
│   ├── 设计文档.md            # ★ 总体设计与架构决策（T 系列冻结决议，当前版本见文档头行）
│   ├── 开发规范.md            # ★ 工程规范（目录边界/命名/命令流程/测试门禁/Git/常见坑）
│   └── superpowers/
│       ├── specs/             # ★ 批次详细设计（竖井 / 加固批 / 模块 2，均已回填）
│       └── plans/             # 实施计划（对应批次均已执行完毕）
├── crates/                    # 业务无关的可移植部分
│   ├── contract/              # 契约层：载荷类型 / 错误出口（对应 electron-shell-bench 的 shared/）
│   │   └── src/               #   lib.rs / error.rs / payloads.rs
│   └── shell-core/            # 壳核心：统一入口 invoke + 壳命令（对应 electron/shell/）
│       ├── build.rs           #   Windows manifest 嵌入（Common-Controls 6.0）
│       └── src/               #   lib.rs / app_info.rs / invoke.rs
│                              #   window.rs（窗口域五命令）/ window_ready.rs（揭示就绪）
│                              #   reveal.rs（揭示三路状态机）/ crash_guard.rs（崩溃限次语义）
├── src-tauri/                 # 应用入口与业务接线层（业务只在这里出现）
│   ├── Cargo.toml             #   依赖已 pin（tauri 2.13.1 / tauri-specta =rc.30 …）
│   ├── build.rs               #   AppManifest 命令声明（ACL 权限项自动生成，加载期硬依赖）
│   ├── tauri.conf.json        #   窗口（无边框/隐藏起步/min 960×640）/ frontendDist / CSP
│   ├── icon-source.svg        #   图标占位源图（npm run icon 的输入）
│   ├── icons/                 #   生成物全套（ico/png/icns，工具产出勿手改）
│   ├── capabilities/          #   capability ACL（按命令授权，default.toml，零 core:window）
│   ├── permissions/           #   build.rs 自动生成的 allow-*/deny-* 权限项
│   └── src/
│       ├── main.rs            #   入口：三件套唯一收集点 + 揭示接线
│       ├── commands/mod.rs    #   业务命令 demo_ping（N1 例外，spec §3）
│       ├── probes.rs          #   三方一致性探针（8 命令 × 三面）+ 图标产物断言
│       ├── acl_tests.rs       #   三件套与 ACL 运行时负向断言
│       └── boundary_probe.rs  #   边界探针（crate 方向 / 命令宏分布 / 统一入口 / 壳命令注册表）
├── src/                       # 前端（React + TS）
│   ├── main.tsx               #   入口：调用 + 揭示就绪信号（double-rAF）
│   ├── components/            #   WindowControls（自绘三按钮 + 自定义拖拽）
│   ├── generated/bindings.ts  #   specta 生成的 TS 客户端（入库，漂移门守护）
│   └── lib/                   #   errors.ts 错误归一化 / format.ts（vitest 覆盖）
└── e2e/                       # 端到端测试（tauri-driver，见设计文档 T7；模块期补齐）
```

## 与 electron-shell-bench 的模块映射

> `electron-shell-bench` = 作者本地参照项目（仅语义对照，不随本仓库发布）；本表与设计文档 T2 表共同构成对照依据，均在仓库内自包含。

| electron-shell-bench | tauri-shell-bench | 语义 |
|---|---|---|
| `electron/shell/` | `crates/shell-core/` | 壳核心，零业务依赖，可整目录移植 |
| `shared/` | `crates/contract/` | 契约单一事实源（双侧共享） |
| `electron/main.ts` + `electron/index.ts` | `src-tauri/` | 引导 + 业务接线（业务只在这里出现） |
| `preload.ts`（手写泛型桥） | `src/generated/`（代码生成） | 翻译问题的终极解：生成替代手写 |
| `src/`（渲染端） | `src/`（前端） | UI 层 |
| `e2e/` | `e2e/` | 端到端测试 |
| `docs/` | `docs/` | 设计文档 / 批次 specs / 开发规范 |

## 文档

| 文档 | 内容 |
|---|---|
| [`docs/设计文档.md`](./docs/设计文档.md) | ★ 总体设计与架构决策（T 系列冻结决议；**当前版本见文档头行**，头行随修订记录同步——T16 规则） |
| [`docs/开发规范.md`](./docs/开发规范.md) | ★ 工程规范——目录边界、命名、命令五步流程、测试与门禁、Git 与文档工作流、实测常见坑 |
| [`docs/superpowers/specs/2026-12-23-vertical-slice-design.md`](./docs/superpowers/specs/2026-12-23-vertical-slice-design.md) | 竖井批次设计（已冻结并实施回填，横切地基 §2 在此） |
| [`docs/superpowers/specs/2026-12-25-probe-hardening-design.md`](./docs/superpowers/specs/2026-12-25-probe-hardening-design.md) | 探针/测试加固批设计（v0.3，已实施回填） |
| [`docs/superpowers/specs/2026-12-28-module2-window-design.md`](./docs/superpowers/specs/2026-12-28-module2-window-design.md) | 模块 2 窗口与揭示批次设计（v0.3，已实施回填） |
| [`docs/superpowers/plans/`](./docs/superpowers/plans/) | 对应批次的实施计划（均已执行完毕，勾选与证据在各计划/spec 内） |
| `docs/架构与移植指南.md` | T13 留项，由批次设计提炼；**尚未创建** |

## 许可

MIT。

**依赖许可证策略**：以 [`deny.toml`](./deny.toml) 白名单为准（T14/T15 口径，`cargo deny` 守门，T9）——GPL/AGPL 任何场景禁止，MPL 等文件级 copyleft 仅禁止进入随应用分发的代码。
