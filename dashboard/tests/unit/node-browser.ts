import { FakePage, MemoryStorage } from './browser.fakes';

if (typeof document === 'undefined') {
  const page = new FakePage();
  const install = (name: string, value: unknown) =>
    Object.defineProperty(globalThis, name, { get: () => value, configurable: true });
  install('window', globalThis);
  install('localStorage', new MemoryStorage());
  install('sessionStorage', new MemoryStorage());
  install('location', page.location);
  install('history', page.history);
}
