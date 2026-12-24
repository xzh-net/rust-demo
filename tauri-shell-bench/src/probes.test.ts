import { describe, expect, it } from 'vitest'

// 围栏探针（spec §2.3 前端围栏 / §4 #4）：源码面机器断言。
// 源文本经 vite raw glob 读取（不引 node:fs —— 项目未装 @types/node，tsc 面解析不了 node: 内置模块）。
const rawSources = import.meta.glob('./**/*.{ts,tsx}', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as unknown as Record<string, string>

// 遍历 `src/**/*.{ts,tsx}`，排除 `src/generated/**`（生成物，其 __TAURI_* 为预期内容）与 `*.test.ts`
const isExcluded = (path: string): boolean =>
  path.startsWith('src/generated/') || path.endsWith('.test.ts')

const prodSources: Array<[string, string]> = Object.entries(rawSources)
  .map(([key, content]) => [key.replace(/^\.\//, 'src/'), content] as [string, string])
  .filter(([path]) => !isExcluded(path))

function importSpecifiers(content: string): string[] {
  const specs: string[] = []
  const patterns = [
    /\bfrom\s*['"]([^'"]+)['"]/g, // import/export ... from 'x'
    /\bimport\s*\(\s*['"]([^'"]+)['"]\s*\)/g, // 动态 import('x')
    /^\s*import\s+['"]([^'"]+)['"]/gm, // 副作用 import 'x'
  ]
  for (const re of patterns) {
    for (const m of content.matchAll(re)) {
      specs.push(m[1])
    }
  }
  return specs
}

describe('前端围栏探针', () => {
  it('import 说明符不以 @tauri-apps/api 开头（只许经 generated 绑定）', () => {
    for (const [path, content] of prodSources) {
      for (const spec of importSpecifiers(content)) {
        expect(
          spec.startsWith('@tauri-apps/api'),
          `${path} 直连 @tauri-apps/api：${spec}`,
        ).toBe(false)
      }
    }
  })

  it('源码不含 __TAURI 字样（禁直连）', () => {
    for (const [path, content] of prodSources) {
      expect(content.includes('__TAURI'), `${path} 含 __TAURI 字样`).toBe(false)
    }
  })

  it('含 fail: true 的文件集合恰为 ["src/main.tsx"]（spec §3 生产限制）', () => {
    const withFail = prodSources
      .filter(([, content]) => content.includes('fail: true'))
      .map(([path]) => path)
      .sort()
    expect(withFail).toEqual(['src/main.tsx'])
  })
})
