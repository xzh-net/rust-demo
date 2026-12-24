import { describe, expect, it } from 'vitest'
import { normalizeError, type ShellError } from './errors'

// fixture：Spike-2 实测框架拒绝载荷（spec §2.2 回填，字符串原样）
const ACL_REJECT =
  'app_info not allowed. Permissions associated with this command: allow-app-info'
const NOT_FOUND_REJECT = 'x not allowed. Command not found'
// fixture：Task 9 实测窗口形态 ACL 拒绝载荷（spec §2.2 v0.6 回填，与 src-tauri/src/acl_tests.rs 逐字同源）
const ACL_WINDOW_REJECT =
  'demo_ping not allowed on window "other", webview "other", URL: local\n\nallowed on: [windows: "main", URL: local]\n\nreferenced by: capability: default, permission: allow-demo-ping'

// 四案例共用断言（简报 Step 1）：traceId 均 8 位小写 hex、retryable === false
function expectTraceShape(e: ShellError): void {
  expect(e.traceId).toMatch(/^[0-9a-f]{8}$/)
  expect(e.retryable).toBe(false)
}

describe('normalizeError', () => {
  it('后端四字段对象 → 原样透传（code 不变）', () => {
    const dto: ShellError = {
      code: 'BIZ_DEMO_PING_FAILED',
      message: 'demo:ping 故障注入触发',
      traceId: 'abcd1234',
      retryable: false,
    }
    const out = normalizeError(dto)
    expect(out).toEqual(dto)
    expect(out.code).toBe('BIZ_DEMO_PING_FAILED')
    expectTraceShape(out)
  })

  it('ACL 拒绝载荷 → SHELL_UNAUTHORIZED', () => {
    const out = normalizeError(ACL_REJECT)
    expect(out.code).toBe('SHELL_UNAUTHORIZED')
    expectTraceShape(out)
  })

  it('窗口未授权 ACL 拒绝载荷 → SHELL_UNAUTHORIZED（T9 实测回填）', () => {
    const out = normalizeError(ACL_WINDOW_REJECT)
    expect(out.code).toBe('SHELL_UNAUTHORIZED')
    expectTraceShape(out)
  })

  it('未注册载荷 → SHELL_COMMAND_NOT_FOUND', () => {
    const out = normalizeError(NOT_FOUND_REJECT)
    expect(out.code).toBe('SHELL_COMMAND_NOT_FOUND')
    expectTraceShape(out)
  })

  it('其他字符串/对象 → SHELL_UNKNOWN', () => {
    const others: unknown[] = [
      new Error('boom'),
      // 共享前缀陷阱（spec §2.2 ⚠️）：只匹配 `not allowed` 必错——不得命中前两形态
      'app_info not allowed',
      // 四键不齐 / 键型不符：不是可解析的四字段 DTO
      { code: 'SHELL_INTERNAL' },
      { code: 1, message: 2, traceId: 3, retryable: 4 },
      42,
    ]
    for (const e of others) {
      const out = normalizeError(e)
      expect(out.code).toBe('SHELL_UNKNOWN')
      expect(out.message).toBe(String(e))
      expectTraceShape(out)
    }
    // message 取 String(e) 截断（与 contract::scrub 的 400 上限对齐）
    const long = normalizeError('x'.repeat(1000))
    expect(long.message.length).toBeLessThanOrEqual(400)
  })
})
