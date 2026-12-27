// 前端错误归一化（spec §2.2，三层错误链路之 #1c）。
// - 后端四字段 DTO → 值原样透传（防御性 pick 四字段，多余键丢弃——spec C6）；
// - 框架拒绝按**后缀特征**赋码——Spike-2 实测两种形态共享 `not allowed` 前缀，
//   禁只匹配 `not allowed`；
// - 其余一切 reject → SHELL_UNKNOWN。

export interface ShellError {
  code: string
  message: string
  traceId: string
  retryable: boolean
}

/** message 截断上限：与 contract::scrub 的 400 字符上限对齐。 */
export const MESSAGE_MAX = 400

// Spike-2 实测后缀特征（spec §2.2 归一化码表）
const ACL_MARKER = 'Permissions associated with this command'
// Task 9 实测回填（spec §2.2 v0.6）：窗口/webview/来源不匹配的 ACL 拒绝形状特征段
const ACL_WINDOW_MARKER = 'not allowed on window'
const NOT_FOUND_MARKER = 'Command not found'

/** 是否为可解析的四字段 DTO（键齐且键型相符）。 */
function isFourFieldDto(e: unknown): e is ShellError {
  if (typeof e !== 'object' || e === null) return false
  const o = e as Record<string, unknown>
  return (
    typeof o.code === 'string' &&
    typeof o.message === 'string' &&
    typeof o.traceId === 'string' &&
    typeof o.retryable === 'boolean'
  )
}

/** 前端自生成 traceId：8 位小写 hex（与 contract::new_trace_id 同形）。 */
function newTraceId(): string {
  let hex = ''
  for (let i = 0; i < 4; i++) {
    hex += Math.floor(Math.random() * 256)
      .toString(16)
      .padStart(2, '0')
  }
  return hex
}

export function normalizeError(e: unknown): ShellError {
  if (isFourFieldDto(e)) {
    // spec C6/M6：防御性 pick 四字段——多余键（如 cause）丢弃，"出端恒四字段"由归一化层自证。
    return {
      code: e.code,
      message: e.message,
      traceId: e.traceId,
      retryable: e.retryable,
    }
  }
  const text = String(e)
  const message = text.length > MESSAGE_MAX ? text.slice(0, MESSAGE_MAX) : text
  const code = text.includes(ACL_MARKER) || text.includes(ACL_WINDOW_MARKER)
    ? 'SHELL_UNAUTHORIZED'
    : text.includes(NOT_FOUND_MARKER)
      ? 'SHELL_COMMAND_NOT_FOUND'
      : 'SHELL_UNKNOWN'
  return { code, message, traceId: newTraceId(), retryable: false }
}
