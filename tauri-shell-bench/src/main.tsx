import { useCallback, useEffect, useState, type MouseEvent as ReactMouseEvent } from 'react'
import { createRoot } from 'react-dom/client'
import { WindowControls, applyMaximizedReturn } from './components/WindowControls'
import { commands } from './generated/bindings'
import { normalizeError } from './lib/errors'
import { describeAppInfo, describePingResult } from './lib/format'

// 冒烟按钮参数（spec §3 生产限制：全项目唯一允许 `fail: true` 的位置，probes 围栏锁定）。
// 注：generated 绑定 demoPing 为位置参数 `(echo, fail)`，此处对象仅作具名传参之用。
const smokeArgs = { echo: null, fail: true } as const

function App() {
  const [appInfo, setAppInfo] = useState<string>('加载中…')
  const [ping, setPing] = useState<string>('')
  const [smoke, setSmoke] = useState<string>('')
  // 最大化态（spec D5）：初值经 windowIsMaximized 同步，切换经 windowMaximize 返回值回填——
  // 标题栏双击与最大化按钮共享本态（自家点击不陈旧，spec §2）。
  const [maximized, setMaximized] = useState<boolean>(false)

  useEffect(() => {
    Promise.all([commands.appInfo(), commands.demoPing('hi', null)])
      .then(([info, pingResult]) => {
        setAppInfo(describeAppInfo(info))
        setPing(describePingResult(pingResult))
      })
      .catch((e: unknown) => {
        setAppInfo(JSON.stringify(normalizeError(e), null, 2))
      })
  }, [])

  // 揭示就绪信号（spec D2 路径①）：挂载后 double-requestAnimationFrame 再发——
  // 首帧绘制后才宣告就绪；错误只记不抛（10s 超时路 / 加载路兜底仍在）。
  useEffect(() => {
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        commands.windowReady().catch((e: unknown) => {
          console.error('windowReady 就绪信号发送失败（三路兜底继续生效）', e)
        })
      })
    })
  }, [])

  const runSmoke = () => {
    commands
      .demoPing(smokeArgs.echo, smokeArgs.fail)
      .then((pingResult) => setSmoke(describePingResult(pingResult)))
      .catch((e: unknown) => setSmoke(JSON.stringify(normalizeError(e), null, 2)))
  }

  // 最大化态初值同步（spec D4 window_is_maximized）：挂载即回读，失败只记不抛。
  useEffect(() => {
    commands
      .windowIsMaximized()
      .then((ret) => setMaximized((cur) => applyMaximizedReturn(cur, ret)))
      .catch((e: unknown) => {
        console.error('windowIsMaximized 初值同步失败', e)
      })
  }, [])

  // 最大化切换（spec D5）：windowMaximize 返回值驱动纯函数回填——按钮与双击共用。
  const toggleMaximize = useCallback(() => {
    commands
      .windowMaximize()
      .then((ret) => setMaximized((cur) => applyMaximizedReturn(cur, ret)))
      .catch((e: unknown) => {
        console.error('windowMaximize 失败', e)
      })
  }, [])

  // 标题栏拖拽（spec D5 / Q1 裁定）：仅主键（button===0）→ window_start_dragging；
  // 不用 data-tauri-drag-region 属性（零 core:window ACL 前提）。失败只记不抛。
  const startDragging = (e: ReactMouseEvent<HTMLDivElement>) => {
    if (e.button !== 0) return
    commands.windowStartDragging().catch((err: unknown) => {
      console.error('windowStartDragging 失败', err)
    })
  }

  return (
    <>
      <div
        data-testid="window-titlebar"
        className="window-titlebar"
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'flex-end',
          height: 32,
          minHeight: 32,
          userSelect: 'none',
          WebkitUserSelect: 'none',
          cursor: 'default',
          background: '#f3f3f3',
        }}
        onMouseDown={startDragging}
        onDoubleClick={toggleMaximize}
      >
        <WindowControls maximized={maximized} onToggleMaximize={toggleMaximize} />
      </div>
      <main>
        <h1>Tauri Shell Bench</h1>
        <pre>{appInfo}</pre>
        <pre>{ping}</pre>
        <button onClick={runSmoke}>冒烟：demoPing 故障注入</button>
        <pre>{smoke}</pre>
      </main>
    </>
  )
}

const root = document.getElementById('root')
if (!root) {
  throw new Error('missing #root element')
}

createRoot(root).render(<App />)
