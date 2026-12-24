import { defineConfig } from 'vitest/config'
import react from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react()],
  test: {
    include: ['src/**/*.test.ts'],
    // B3: vitest exits 1 when no test files exist; remove once Task 8 lands real tests.
    passWithNoTests: true,
  },
})
