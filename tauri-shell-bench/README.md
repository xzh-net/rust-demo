# tauri-shell-bench

> 业务无关的通用 Tauri 桌面应用壳——为 AI 智能体应用提供可复用底座。

**当前阶段：设计完成，待复审冻结**（设计文档 v0.6 + 竖井批次设计 v0.4）→ 实施计划 → 实现
与作者本地的 Electron 项目 `electron-shell-bench` 同构（该仓库不随本项目发布）：同一套壳工程方法论，用 Rust/Tauri 表述；代码零复用、语义反移植——`docs/设计文档.md` **自包含**，无需上游仓库即可实施。

## 目录结构

```
tauri-shell-bench/
├── README.md                  # 本文件
├── Cargo.toml                 # cargo workspace 根（壳边界第一道守护在此声明）
├── rust-toolchain.toml        # 工具链锁定 1.100.1（已就位）
├── package.json               # 前端工具链（engines + packageManager 已锁）
├── .gitignore
├── docs/
│   ├── 设计文档.md            # ★ 总体设计与架构决策 T1–T13（v0.6 待复审）
│   └── superpowers/
│       ├── specs/             # ★ 批次详细设计（首个：竖井 v0.4 待复审）
│       └── plans/             # 实施计划（下一步）
├── crates/                    # 业务无关的可移植部分
│   ├── contract/              # 契约层：载荷类型 / guards / 错误出口
│   │   └── src/lib.rs         #   （对应 electron-shell-bench 的 shared/，结构占位）
│   └── shell-core/            # 壳核心：窗口、托盘、更新器、命令包装层、安全基线
│       └── src/lib.rs         #   （对应 electron-shell-bench 的 electron/shell/，结构占位）
├── src-tauri/                 # 应用入口与业务接线层
│   ├── Cargo.toml             #   依赖已 pin（tauri 2.13.1 / tauri-specta =rc.30 …）
│   ├── build.rs               #   AppManifest 声明（加载期硬依赖，Spike 实测）
│   ├── tauri.conf.json        #   最小配置已建（窗口/frontendDist/CSP 待补齐）
│   ├── icons/icon.ico         #   DIB 图标（Spike 期占位，正式图标后补）
│   └── src/main.rs            #   当前为 Spike 验证代码（首提交前清理，spec §6）
├── src/                       # 前端（React + TS，脚手架待建）
│   └── generated/             #   specta 生成的 TS 客户端（替代手写 preload 桥）
└── e2e/                       # 端到端测试（tauri-driver，见设计文档 T7）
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

## 文档地图

- `docs/设计文档.md` — 总体设计与架构决策 T1–T13（**v0.6 待复审，复审通过后冻结**）
- `docs/superpowers/specs/2026-12-23-vertical-slice-design.md` — 竖井批次设计（**v0.4 待复审**；横切地基 §2 在此）
- `docs/开发规范.md` — 待创建（T13：竖井后成文，上游规范的 Rust 版翻译 + 补）
- `docs/架构与移植指南.md` — 待创建（T13：竖井后由批次设计提炼成文）

## 状态说明（2026-12-23）

- **已完成**：仓库结构、工具链锁定（Rust 1.100.1 / Node 22 / npm 10 / MSVC 2022）、依赖 pin、两个技术 Spike（specta 生成链 + ACL mock，实测回填 spec §6）
- **进行中**：两份设计文档待复审冻结
- **未开始**：实施计划（writing-plans）、前端脚手架、正式实现（spec T10 十步）、首个提交（含 CI 首推即挂）
- 开源许可：MIT；**依赖许可证策略**：只允许 MIT/Apache-2.0/BSD（`cargo deny` 守门，T9）
