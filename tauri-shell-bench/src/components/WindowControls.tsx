import type { MouseEvent as ReactMouseEvent } from 'react'
import { commands, type MaximizedState } from '../generated/bindings'

// 自绘窗口三按钮 + 最大化态纯函数（spec D5，模块 2 Task 6）。
// 围栏红线：只经 generated 绑定消费窗口域命令——零 `@tauri-apps/api` 直连、
// 零 `data-tauri-drag-region`（Q1 裁定：拖拽走 `window_start_dragging` 自家命令）。

/**
 * 最大化态回填纯函数（spec D5）：`windowMaximize`/`windowIsMaximized` 命令返回值为
 * 唯一真源——初始 false → toggle 序列完全由返回值翻转；返回值缺省（命令失败）时维持现态。
 */
export function applyMaximizedReturn(
  current: boolean,
  returned: Pick<MaximizedState, 'maximized'> | undefined,
): boolean {
  return returned ? returned.maximized : current
}

export type WindowControlsProps = {
  /** 当前最大化态（挂载方用 `applyMaximizedReturn` 回填维护，与标题栏双击共享同一态）。 */
  maximized: boolean
  /** 最大化切换：由挂载方执行 `windowMaximize` 并回填——按钮与标题栏双击共用一条回填路。 */
  onToggleMaximize: () => void
}

const minimizeIcon = (
  <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" focusable="false">
    <path d="M0 5h10" stroke="currentColor" strokeWidth="1" />
  </svg>
)

const maximizeIcon = (
  <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" focusable="false">
    <rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" />
  </svg>
)

const restoreIcon = (
  <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" focusable="false">
    <rect x="0.5" y="2.5" width="7" height="7" fill="none" stroke="currentColor" />
    <path d="M2.5 2.5V0.5h8v7H8.5" fill="none" stroke="currentColor" />
  </svg>
)

const closeIcon = (
  <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" focusable="false">
    <path d="M0 0l10 10M10 0L0 10" stroke="currentColor" strokeWidth="1" />
  </svg>
)

// 最小可用样式（完整 chrome 样式留模块 11，spec D5 弃项）。
const controlsCss = `
.window-controls { display: flex; height: 100%; }
.window-control {
  display: inline-flex; align-items: center; justify-content: center;
  width: 46px; height: 32px; padding: 0; border: none;
  background: transparent; color: #1b1b1b; cursor: default;
}
.window-control:hover { background: rgba(0, 0, 0, 0.08); }
.window-control--close:hover { background: #e81123; color: #ffffff; }
`

/** 最小化 / 最大化（或还原）/ 关闭 三按钮（spec D5：title + aria 标签齐）。 */
export function WindowControls({ maximized, onToggleMaximize }: WindowControlsProps) {
  const minimize = () => {
    commands.windowMinimize().catch((e: unknown) => {
      console.error('windowMinimize 失败', e)
    })
  }
  const close = () => {
    commands.windowClose().catch((e: unknown) => {
      console.error('windowClose 失败', e)
    })
  }
  // 容器吞掉 mousedown/dblclick 冒泡：按钮点击不触发标题栏拖拽/双击最大化
  // （R3「三按钮点击行为」人工确认的前提）。
  const swallow = (e: ReactMouseEvent<HTMLDivElement>) => e.stopPropagation()

  const maximizeLabel = maximized ? '还原' : '最大化'

  return (
    <>
      <style>{controlsCss}</style>
      <div
        className="window-controls"
        data-testid="window-controls"
        role="group"
        aria-label="窗口控制"
        onMouseDown={swallow}
        onDoubleClick={swallow}
      >
        <button
          type="button"
          className="window-control window-control--minimize"
          data-testid="window-control-minimize"
          title="最小化"
          aria-label="最小化"
          onClick={minimize}
        >
          {minimizeIcon}
        </button>
        <button
          type="button"
          className="window-control window-control--maximize"
          data-testid="window-control-maximize"
          data-maximized={maximized ? 'true' : 'false'}
          title={maximizeLabel}
          aria-label={maximizeLabel}
          onClick={onToggleMaximize}
        >
          {maximized ? restoreIcon : maximizeIcon}
        </button>
        <button
          type="button"
          className="window-control window-control--close"
          data-testid="window-control-close"
          title="关闭"
          aria-label="关闭"
          onClick={close}
        >
          {closeIcon}
        </button>
      </div>
    </>
  )
}
