import { expect, openDashboard, test } from './helpers';

test('the dashboard is served with a strict Content-Security-Policy, nosniff and same-origin', async ({
  page,
  tasksServer,
}) => {
  const headers = (await page.request.get('/')).headers();
  const csp = headers['content-security-policy'];
  expect(csp).toContain("default-src 'none'");
  const bundle = String.raw`http://localhost:\d+/assets/compmd/[^/]+/compmd/`;
  expect(csp).toMatch(
    new RegExp(
      String.raw`script-src 'sha256-[A-Za-z0-9+/=]+' 'sha256-[A-Za-z0-9+/=]+' 'wasm-unsafe-eval' http://localhost:\d+/assets/compmd/[^/]+/compmd\.js ${bundle}frames/(;|$)`,
    ),
  );
  expect(csp).toMatch(new RegExp(`frame-src ${bundle}(;|$)`));
  expect(csp).not.toContain('packs');
  expect(csp).toContain("connect-src 'self' https: http:");
  expect(csp).toContain("frame-ancestors 'none'");
  expect(csp).not.toContain("'unsafe-eval'");
  expect(csp).not.toMatch(/script-src[^;]*('unsafe-inline'|'self')/);
  expect(headers['x-content-type-options']).toBe('nosniff');
  expect(headers['cross-origin-resource-policy']).toBe('same-origin');

  await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
  await expect(page.locator('.task-card').first()).toBeVisible();
});
