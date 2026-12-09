// The unit tests' browser, in Node (ATM-918): the fakes of browser.fakes.ts where the browser's own storages, location
// and history would be, so the modules that read them run without a DOM. Under jsdom (a page) nothing is replaced.
// Each test file starts on a fresh page with empty storages (Vitest runs every file in a module scope of its own).
// Each is a getter on globalThis, as the browser's are on window, so a test can make reading one throw (site data
// blocked) with `vi.spyOn(globalThis, 'localStorage', 'get')`.
import { FakePage, MemoryStorage } from './browser.fakes';

if (typeof document === 'undefined') {
  const page = new FakePage();
  const install = (name: string, value: unknown) =>
    Object.defineProperty(globalThis, name, { get: () => value, configurable: true });
  // `window` is the global object, as in a browser: what a page sets on it (Tauri's IPC mock, `__TAURI_INTERNALS__`)
  // is a global
  install('window', globalThis);
  install('localStorage', new MemoryStorage());
  install('sessionStorage', new MemoryStorage());
  install('location', page.location);
  install('history', page.history);
}
