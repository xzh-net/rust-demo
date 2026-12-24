import { describe, expect, it } from 'vitest'
import type { AppInfo, PingResult } from '../generated/bindings'
import { describeAppInfo, describePingResult } from './format'

// 样本：spec §3 字段（AppInfo 五字段 / PingResult 两字段）
const appInfo: AppInfo = {
  name: 'tauri-shell-bench',
  version: '0.1.0',
  platform: 'windows',
  os: 'windows 10.0.26100',
  packaged: false,
}

const pingResult: PingResult = {
  pong: 'hi',
  receivedAt: 1700000000000,
}

describe('describeAppInfo', () => {
  it('输出含 name/version/platform/os/packaged 五字段值', () => {
    const out = describeAppInfo(appInfo)
    expect(out).toContain('tauri-shell-bench')
    expect(out).toContain('0.1.0')
    expect(out).toContain('windows')
    expect(out).toContain('windows 10.0.26100')
    expect(out).toContain('false')
  })
})

describe('describePingResult', () => {
  it('PingResult.receivedAt 可读（camelCase 链路证明）', () => {
    const out = describePingResult(pingResult)
    expect(out).toContain('hi')
    // receivedAt（毫秒时间戳）→ ISO 可读时间；字段名 camelCase 即链路证明
    expect(out).toContain('2023-11-14T22:13:20.000Z')
  })
})
