import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { defineConfig, devices } from '@playwright/test';

const checkout = fileURLToPath(new URL('.', import.meta.url));
const PORT = 4173 + (parseInt(createHash('sha1').update(checkout).digest('hex').slice(0, 6), 16) % 800);

export default defineConfig({
  testDir: 'tests/e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  snapshotPathTemplate: '{testDir}/__screenshots__/{testFilePath}/{arg}-{platform}{ext}',
  expect: { toHaveScreenshot: { threshold: 0.05, maxDiffPixels: 50 } },
  use: {
    ...devices['Desktop Chrome'],
    viewport: { width: 1280, height: 900 },
    colorScheme: 'dark',
    reducedMotion: 'reduce',
    locale: 'en-US',
    timezoneId: 'UTC',
    trace: 'on-first-retry',
  },
  projects: [
    {
      name: 'svelte',
      testIgnore: /real-review\.spec\.ts/,
      grepInvert: /@timed/,
      use: { baseURL: `http://localhost:${PORT}/` },
    },
    {
      name: 'webkit',
      testIgnore: /real-review\.spec\.ts/,
      grep: /@webkit/,
      grepInvert: /@timed/,
      dependencies: ['svelte'],
      use: {
        ...devices['Desktop Safari'],
        viewport: { width: 1280, height: 900 },
        baseURL: `http://localhost:${PORT}/`,
      },
    },
    {
      name: 'timed',
      testIgnore: /real-review\.spec\.ts/,
      grep: /@timed/,
      dependencies: ['webkit'],
      workers: 1,
      use: { baseURL: `http://localhost:${PORT}/` },
    },
    { name: 'measure', testMatch: /real-review\.spec\.ts/, dependencies: ['timed'] },
  ],
  webServer: {
    command: 'node tests/e2e/serve.mjs',
    url: `http://localhost:${PORT}/`,
    env: { PORT: String(PORT) },
    reuseExistingServer: false,
  },
});
