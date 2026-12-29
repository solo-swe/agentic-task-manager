// @vitest-environment node
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { devFallback, removeDevFallback, writeDevFallback } from '../../build/finish-page';

describe('the dev server fallback', () => {
  const dist = () => {
    const dir = mkdtempSync(join(tmpdir(), 'atm-dist-'));
    writeFileSync(join(dir, 'tasks-dashboard.html'), '<html>the page</html>');
    return dir;
  };

  it('is index.html beside the page, a copy of it, written again over an older one', () => {
    const dir = dist();
    expect(devFallback(dir)).toBe(`${dir}/index.html`);
    writeFileSync(devFallback(dir), 'an older page');
    writeDevFallback(dir);
    expect(readFileSync(devFallback(dir), 'utf8')).toBe('<html>the page</html>');
  });

  it('is removed, and removing none is fine', () => {
    const dir = dist();
    writeDevFallback(dir);
    removeDevFallback(dir);
    expect(existsSync(devFallback(dir))).toBe(false);
    expect(() => removeDevFallback(dir)).not.toThrow();
    expect(existsSync(join(dir, 'tasks-dashboard.html'))).toBe(true);
  });
});
