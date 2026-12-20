// @vitest-environment node
// ATM-1075: projects get colors of their own per theme and mode, --project-1 … --project-8, apart from the themes'
// status colors. Targets (docs/theme-validation.md):
//   every pair at least 15 apart (OKLab distance ×100, the dataviz validator's normal-vision floor)
//   each a label's color: 3:1 on the surface and on its 15% tint; High contrast: 4.5:1
import { describe, expect, it } from 'vitest';
import { THEMES } from '../../src/lib/appearance';
import { PROJECT_COLOR_COUNT } from '../../src/lib/project-colors';
import { contrast, distance, palette, rgb, tint } from './theme-tokens';

const APART = 15;
const NAMES = Array.from({ length: PROJECT_COLOR_COUNT }, (_, i) => `project-${i + 1}`);

it('the dashboard picks among the eight project tokens', () => {
  expect(PROJECT_COLOR_COUNT).toBe(8);
});

for (const { id } of THEMES) {
  for (const mode of ['dark', 'light'] as const) {
    describe(`${id} ${mode}`, () => {
      // Light mode adds to dark, as in the browser
      const t = mode === 'light' ? { ...palette(id, 'dark'), ...palette(id, 'light') } : palette(id, mode);
      const LABEL = id === 'high-contrast' ? 4.5 : 3;

      it('sets every project color, as a color', () => {
        for (const name of NAMES) expect(() => rgb(t[name]), name).not.toThrow();
      });

      it(`every two project colors are at least ${APART} apart`, () => {
        for (let i = 0; i < NAMES.length; i++)
          for (let j = i + 1; j < NAMES.length; j++)
            expect(distance(t[NAMES[i]], t[NAMES[j]]), `${NAMES[i]} and ${NAMES[j]}`).toBeGreaterThanOrEqual(APART);
      });

      it(`each reads as a label: ${LABEL}:1 on the surface and on its tint`, () => {
        for (const name of NAMES) {
          expect(contrast(t[name], t.surface), `${name} on the surface`).toBeGreaterThanOrEqual(LABEL);
          expect(contrast(t[name], tint(t[name], t.surface, 0.15)), `${name} on its tint`).toBeGreaterThanOrEqual(
            LABEL,
          );
        }
      });
    });
  }
}
