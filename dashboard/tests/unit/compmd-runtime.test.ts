import { afterEach, describe, expect, it, vi } from 'vitest';
import { followScheme, resetRuntime, sandboxOf } from '../../src/lib/compmd-runtime';
import type { CompmdModule } from '../../src/lib/compmd';

vi.mock('../../src/lib/compmd', () => ({ sandboxOptions: (compmd: unknown) => ({ optionsFor: compmd }) }));

class FakeObserver {
  static made: FakeObserver[] = [];
  target: unknown = null;
  options: MutationObserverInit | null = null;
  connected = false;
  constructor(private readonly callback: () => void) {
    FakeObserver.made.push(this);
  }
  observe(target: unknown, options: MutationObserverInit) {
    this.target = target;
    this.options = options;
    this.connected = true;
  }
  disconnect() {
    this.connected = false;
  }
  notify() {
    if (this.connected) this.callback();
  }
}

describe('CompMD for the whole document', () => {
  afterEach(() => {
    resetRuntime();
    vi.unstubAllGlobals();
    FakeObserver.made = [];
  });

  const module = () => {
    const sandbox = { open: vi.fn() };
    return { compmd: { createSandbox: vi.fn(() => sandbox) } as unknown as CompmdModule, sandbox };
  };
  const options = () => ({ frames: 'f/', modules: () => undefined, page: 'host' as const });

  it('one sandbox for every text, made the first time; a new module (tests, a reload) makes its own', () => {
    const a = module();
    expect(sandboxOf(a.compmd, options)).toBe(a.sandbox);
    expect(sandboxOf(a.compmd, options)).toBe(a.sandbox);
    expect(a.compmd.createSandbox).toHaveBeenCalledTimes(1);
    const b = module();
    expect(sandboxOf(b.compmd, options)).toBe(b.sandbox);
    expect(b.compmd.createSandbox).toHaveBeenCalledTimes(1);
  });

  it('made with the dashboard’s sandbox options unless told others', () => {
    const a = module();
    sandboxOf(a.compmd);
    expect(a.compmd.createSandbox).toHaveBeenCalledWith({ optionsFor: a.compmd });
  });

  it("one observer of <html>'s theme and mode tells every view; it goes with the last view, and a new view makes another", () => {
    const html = {};
    vi.stubGlobal('document', { documentElement: html });
    vi.stubGlobal('MutationObserver', FakeObserver);
    const one = { scheme: vi.fn() };
    const two = { scheme: vi.fn() };
    const stopOne = followScheme(one);
    const stopTwo = followScheme(two);
    expect(FakeObserver.made).toHaveLength(1);
    const [observer] = FakeObserver.made;
    expect(observer.target).toBe(html);
    expect(observer.options).toEqual({ attributes: true, attributeFilter: ['data-theme', 'data-mode'] });
    observer.notify();
    expect([one.scheme.mock.calls.length, two.scheme.mock.calls.length]).toEqual([1, 1]);
    stopOne();
    observer.notify();
    expect([one.scheme.mock.calls.length, two.scheme.mock.calls.length]).toEqual([1, 2]);
    stopTwo();
    expect(observer.connected).toBe(false);
    followScheme(one);
    expect(FakeObserver.made).toHaveLength(2);
  });

  it('without a MutationObserver (no browser) a view is followed by nothing, and stopping is harmless', () => {
    vi.stubGlobal('MutationObserver', undefined);
    const stop = followScheme({ scheme: vi.fn() });
    expect(() => stop()).not.toThrow();
  });
});
