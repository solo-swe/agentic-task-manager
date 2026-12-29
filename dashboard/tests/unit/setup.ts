import '@testing-library/jest-dom/vitest';
import { afterAll } from 'vitest';

const LOOP_STEPS = 5;
const step = () => new Promise<void>((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
afterAll(async () => {
  if (typeof requestAnimationFrame === 'undefined') return;
  for (let i = 0; i < LOOP_STEPS; i++) await step();
});

if (typeof document !== 'undefined' && !('fonts' in document)) {
  const fonts = Object.assign(new EventTarget(), { ready: Promise.resolve(), status: 'loaded' });
  Object.defineProperty(document, 'fonts', { value: fonts });
}

if (typeof globalThis.ResizeObserver === 'undefined') {
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
}
