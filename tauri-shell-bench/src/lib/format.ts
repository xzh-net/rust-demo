import type { AppInfo, PingResult } from '../generated/bindings'

/** #7b 字段可读：AppInfo 五字段渲染（spec §3）。 */
export function describeAppInfo(info: AppInfo): string {
  return [
    `name: ${info.name}`,
    `version: ${info.version}`,
    `platform: ${info.platform}`,
    `os: ${info.os}`,
    `packaged: ${info.packaged}`,
  ].join('\n')
}

/** ping 结果渲染：`receivedAt`（camelCase 链路）毫秒时间戳 → ISO 可读时间。 */
export function describePingResult(ping: PingResult): string {
  return [`pong: ${ping.pong}`, `receivedAt: ${new Date(ping.receivedAt).toISOString()}`].join('\n')
}
