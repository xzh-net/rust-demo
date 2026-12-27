import { defineConfig } from 'vitest/config'
import react from '@vitejs/plugin-react'

// vitest 收集面（spec C5）：导出供 src/probes.test.ts 断言 include 与围栏双侧同步。
export const TEST_INCLUDE = ['src/**/*.test.{ts,tsx}']

// C5 执行面守卫：收集到的测试模块清单不含 src/smoke.test.tsx（= include 未覆盖 .tsx）
// → 抛错令整个运行失败，证明"该文件确实被执行"，杜绝静默跳过假绿。
// 清单取自报告器 onTestRunEnd（vitest 5 报告器 API，TestModule.relativeModuleId 为相对路径）。
const tsxCollectionGuard = {
  onTestRunEnd: (testModules: ReadonlyArray<{ relativeModuleId: string }>): void => {
    const collected = testModules.map((m) => m.relativeModuleId)
    if (!collected.some((id) => id.endsWith('smoke.test.tsx'))) {
      throw new Error(
        `[C5] vitest 未收集 src/smoke.test.tsx（include 未覆盖 .tsx）；实际收集：${collected.join(', ')}`,
      )
    }
  },
}

export default defineConfig({
  plugins: [react()],
  test: {
    include: TEST_INCLUDE,
    reporters: ['default', tsxCollectionGuard],
  },
})
