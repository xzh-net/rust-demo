import { describe, expect, it } from 'vitest'

// C5 冒烟（spec C5 / T2-3）：证明 vitest include 覆盖 `.test.tsx`。
// 本文件只有在 vite.config.ts 的 include 扩为 `src/**/*.test.{ts,tsx}` 后才会被收集执行；
// 若未被收集（include 未覆盖 .tsx），vite.config.ts 的收集守卫（reporter onTestRunEnd）
// 会令整个 `npm test` 以失败告终——杜绝"新 .test.tsx 被静默跳过 = 假绿"。
describe('tsx 冒烟（include 覆盖 .tsx 才会执行）', () => {
  it('tsx_smoke_runs', () => {
    expect(true).toBe(true)
  })
})
