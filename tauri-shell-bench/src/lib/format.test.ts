import { describe, expect, it } from 'vitest'
import type { AppInfo, PingResult } from '../generated/bindings'
import { describeAppInfo, describePingResult } from './format'

// 样本：spec §3 字段（AppInfo 五字段 / PingResult 两字段）
const appInfo: AppInfo = {
  name: 'tauri-shell-bench',
  version: '0.1.0',
  platform: 'windows',
  // spec §3 格式 `{type} {arch} {release}`（B7 裁定冻结示例 `Windows_NT x64`，release 不锁值）
  os: 'Windows_NT x64 10.0.26100',
  packaged: false,
}

const pingResult: PingResult = {
  pong: 'hi',
  receivedAt: 1700000000000,
}

describe('describeAppInfo', () => {
  it('format_output_labels_fields：五字段带标签精确子串', () => {
    // C3（spec C3 / T8-5）：`toContain('windows')`/`toContain('false')` 弱断言 → 带标签精确子串
    const out = describeAppInfo(appInfo)
    expect(out).toContain('name: tauri-shell-bench')
    expect(out).toContain('version: 0.1.0')
    expect(out).toContain('platform: windows')
    expect(out).toContain('os: Windows_NT x64 10.0.26100')
    expect(out).toContain('packaged: false')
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
