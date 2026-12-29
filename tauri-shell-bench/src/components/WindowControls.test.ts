import { describe, expect, it } from 'vitest'
import { WindowControls, applyMaximizedReturn } from './WindowControls'

// Task 6 纯逻辑测试（裁定 L2：零新依赖——不引 jsdom/testing-library）：
// ① 最大化态纯函数由 windowMaximize 返回值驱动（初始 false → toggle 序列）；
// ② 组件模块导入冒烟（smoke.test.tsx 同款形态）。

describe('WindowControls 纯逻辑（spec D5）', () => {
  it('maximized_state_flips_from_command_return', () => {
    // 初始 false（组件挂载初值）→ 以命令返回值为唯一真源驱动 toggle 序列
    let maximized = false
    maximized = applyMaximizedReturn(maximized, { maximized: true })
    expect(maximized).toBe(true)
    maximized = applyMaximizedReturn(maximized, { maximized: false })
    expect(maximized).toBe(false)
    maximized = applyMaximizedReturn(maximized, { maximized: true })
    expect(maximized).toBe(true)
    // 命令失败（返回值缺省）→ 维持现态，不误翻
    expect(applyMaximizedReturn(maximized, undefined)).toBe(true)
    expect(applyMaximizedReturn(false, undefined)).toBe(false)
  })

  it('controls_render_smoke', () => {
    // 导入冒烟：模块可导入、导出组件函数存在（不渲染 DOM——L2 口径）
    expect(typeof WindowControls).toBe('function')
    expect(typeof applyMaximizedReturn).toBe('function')
  })
})
