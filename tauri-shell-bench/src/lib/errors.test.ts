import { describe, expect, it } from 'vitest'
import type { FrontendError } from '../generated/bindings'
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
  })

  // C2（spec C2 / T8-2）：截断断言精确值——不是 `<=400`（截到 0 也过），必须恰为 MESSAGE_MAX。
  it('truncation_is_exactly_400：超长 message 精确截到 400', () => {
    const long = normalizeError('x'.repeat(1000))
    expect(long.message.length).toBe(400)
    expect(long.message).toBe('x'.repeat(400))
  })

  // C4（spec C4 / T3-1）：四字段**值**逐一断言（此前仅键集断言，值透传无断言）。
  it('from_shell_passthrough_values：code/message/retryable 与构造一致、traceId 断形态', () => {
    const input: FrontendError = {
      code: 'BIZ_DEMO_PING_FAILED',
      message: 'demo:ping 故障注入触发',
      traceId: 'abcd1234',
      retryable: true,
    }
    const out = normalizeError(input)
    expect(out.code).toBe(input.code)
    expect(out.message).toBe(input.message)
    expect(out.retryable).toBe(input.retryable)
    // traceId 形态除外：断 len/hex（spec C4 修法行）
    expect(out.traceId).toHaveLength(8)
    expect(out.traceId).toMatch(/^[0-9a-f]{8}$/)
  })

  // C6（spec C6 / M6）：出端恒四字段——四键齐对象防御性 pick，多余键丢弃。
  it('normalize_picks_four_fields_only：透传含额外键 → 输出恰四键', () => {
    const input = {
      code: 'BIZ_DEMO_PING_FAILED',
      message: 'demo:ping 故障注入触发',
      traceId: 'abcd1234',
      retryable: false,
      cause: '合成额外键（C6 防御纵深）',
    }
    const out = normalizeError(input)
    expect(Object.keys(out).sort()).toEqual(['code', 'message', 'retryable', 'traceId'])
    expect(out).toEqual({
      code: 'BIZ_DEMO_PING_FAILED',
      message: 'demo:ping 故障注入触发',
      traceId: 'abcd1234',
      retryable: false,
    })
    expect('cause' in out).toBe(false)
  })
})
