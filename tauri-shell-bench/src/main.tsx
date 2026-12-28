import { useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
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

  return (
    <main>
      <h1>Tauri Shell Bench</h1>
      <pre>{appInfo}</pre>
      <pre>{ping}</pre>
      <button onClick={runSmoke}>冒烟：demoPing 故障注入</button>
      <pre>{smoke}</pre>
    </main>
  )
}

const root = document.getElementById('root')
if (!root) {
  throw new Error('missing #root element')
}

createRoot(root).render(<App />)
