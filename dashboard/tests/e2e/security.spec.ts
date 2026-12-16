// The page's security headers (T-226, docs/security-review.md F11). tests/e2e/serve.mjs sends what `atm serve` sends
// (tests/scripts/serve.test.mjs checks that side), and the cspGuard fixture fails any test the policy would break.
import { expect, openDashboard, test } from './helpers';

test('the dashboard is served with a strict Content-Security-Policy, nosniff and same-origin', async ({
  page,
  tasksServer,
}) => {
  const headers = (await page.request.get('/')).headers();
  const csp = headers['content-security-policy'];
  expect(csp).toContain("default-src 'none'");
  // The page's own scripts by hash, and the CompMD runtime by its path, which may compile WebAssembly, then the frames'
  // folder CompMD's cspFor names (docs/compmd-rendering-design.md §2, ATM-1029): no 'self', no eval, no inline scripts
  const bundle = String.raw`http://localhost:\d+/assets/compmd/[^/]+/compmd/`;
  expect(csp).toMatch(
    new RegExp(
      String.raw`script-src 'sha256-[A-Za-z0-9+/=]+' 'sha256-[A-Za-z0-9+/=]+' 'wasm-unsafe-eval' http://localhost:\d+/assets/compmd/[^/]+/compmd\.js ${bundle}frames/(;|$)`,
    ),
  );
  // Its only frames: CompMD's sandbox frames, from its bundle (T-285); never the packs
  expect(csp).toMatch(new RegExp(`frame-src ${bundle}(;|$)`));
  expect(csp).not.toContain('packs');
  // A document's data from the web, which CompMD's gate decides on (ATM-1101), and this server
  expect(csp).toContain("connect-src 'self' https: http:");
  expect(csp).toContain("frame-ancestors 'none'");
  expect(csp).not.toContain("'unsafe-eval'");
  expect(csp).not.toMatch(/script-src[^;]*('unsafe-inline'|'self')/);
  expect(headers['x-content-type-options']).toBe('nosniff');
  expect(headers['cross-origin-resource-policy']).toBe('same-origin');

  // And the dashboard works under it: it loads its data and renders (the cspGuard checks nothing was refused)
  await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
  await expect(page.locator('.task-card').first()).toBeVisible();
});
