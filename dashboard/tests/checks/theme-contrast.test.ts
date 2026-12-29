// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { THEMES } from '../../src/lib/appearance';
import { contrast, palette, rgb, scoped, sidebar, tint } from './theme-tokens';

const COLORED = ['accent', 'green', 'yellow', 'red', 'purple', 'pink', 'orange', 'cyan'];

for (const { id } of THEMES) {
  for (const mode of ['dark', 'light'] as const) {
    describe(`${id} ${mode}`, () => {
      const t = palette(id, mode);
      const hc = id === 'high-contrast';
      const TEXT = hc ? 7 : 4.5;
      const LABEL = hc ? 4.5 : 3;
      const surfaces = ['bg', 'surface', 'surface2'];

      it('defines every token as a color', () => {
        for (const name of [
          ...surfaces,
          'border',
          'text',
          'text-muted',
          'on-accent',
          ...COLORED,
          'series-remaining',
          'series-scope',
        ])
          expect(() => rgb(t[name]), name).not.toThrow();
      });

      it(`text: ${TEXT}:1 on every surface, muted text on the surface`, () => {
        for (const s of surfaces) expect(contrast(t.text, t[s]), `text on ${s}`).toBeGreaterThanOrEqual(TEXT);
        expect(contrast(t['text-muted'], t.surface), 'muted text').toBeGreaterThanOrEqual(TEXT);
        expect(contrast(t.text, tint(t.text, t.surface, 0.15)), 'count badge').toBeGreaterThanOrEqual(TEXT);
      });

      it(`colored labels: ${LABEL}:1 on their tint and on the surface`, () => {
        for (const c of COLORED) {
          expect(contrast(t[c], tint(t[c], t.surface, 0.15)), `${c} on its badge`).toBeGreaterThanOrEqual(LABEL);
          expect(contrast(t[c], t.surface), `${c} on the surface`).toBeGreaterThanOrEqual(LABEL);
        }
      });

      it(`text on accent buttons: ${hc ? 7 : 4.5}:1`, () => {
        expect(contrast(t['on-accent'], t.accent)).toBeGreaterThanOrEqual(hc ? 7 : 4.5);
      });

      it('burndown lines stand out from the surface (3:1)', () => {
        for (const s of ['series-remaining', 'series-scope'])
          expect(contrast(t[s], t.surface), s).toBeGreaterThanOrEqual(3);
      });

      it(`the sidebar: names ${TEXT}:1, muted headings ${TEXT}:1 and icons ${LABEL}:1 on it, hovered and current`, () => {
        const rows = sidebar(id, mode);
        for (const [row, under] of Object.entries(rows)) {
          expect(contrast(t.text, under), `names on the ${row}`).toBeGreaterThanOrEqual(TEXT);
          expect(contrast(t['text-muted'], under), `muted on the ${row}`).toBeGreaterThanOrEqual(
            row === 'background' ? TEXT : LABEL,
          );
          expect(contrast(t.accent, under), `the current icon on the ${row}`).toBeGreaterThanOrEqual(LABEL);
        }
      });
    });
  }
}

for (const theme of ['sticky-notes', 'hand-drawn']) {
  for (const mode of ['dark', 'light'] as const) {
    it(`${theme} ${mode}: text, headings and labels on the board`, () => {
      const b = scoped(theme, mode, '.kanban-board');
      for (const name of ['text', 'text-muted', 'board-ink'])
        expect(contrast(b[name], b.surface), name).toBeGreaterThanOrEqual(4.5);
      for (const c of COLORED) expect(contrast(b[c], b.surface), c).toBeGreaterThanOrEqual(3);
    });
  }
}

for (const { id } of THEMES) {
  for (const mode of ['dark', 'light'] as const) {
    it(`${id} ${mode}: a card's project chip reads, its monogram in every project color`, () => {
      const card = scoped(id, mode, '.kanban-card');
      expect(contrast(card.text, card.surface), 'the name').toBeGreaterThanOrEqual(4.5);
      for (let i = 1; i <= 8; i++) {
        const color = card[`project-${i}`];
        const letters = tint(color, card.text, 0.6);
        const fill = tint(color, card.surface, 0.22);
        expect(contrast(letters, fill), `project-${i}'s monogram`).toBeGreaterThanOrEqual(3);
      }
    });
  }
}

for (const mode of ['dark', 'light'] as const) {
  it(`${mode}: a custom Background, Surface or Text color changes the sidebar, which derives from them`, () => {
    const page = mode === 'light' ? palette('default', 'light') : palette('default', 'dark');
    const own = sidebar('default', mode, page);
    const custom = (token: string, color: string) => sidebar('default', mode, { ...page, [token]: color });
    const bgOrSurface = mode === 'light' ? 'surface' : 'bg';
    expect(custom(bgOrSurface, '#336699').background).not.toBe(own.background);
    expect(custom('surface', '#336699').current).not.toBe(own.current);
    expect(custom('text', '#ff0000').hovered).not.toBe(own.hovered);
  });
}

const NOTES = ['yellow', 'pink', 'green', 'blue', 'orange', 'purple'];
for (const mode of ['dark', 'light'] as const) {
  it(`sticky-notes ${mode}: the inks read on every note`, () => {
    const card = scoped('sticky-notes', mode, '.kanban-card');
    for (const note of NOTES) {
      const paper = card[`note-${note}`];
      for (const name of ['text', 'text-muted'])
        expect(contrast(card[name], paper), `${name} on ${note}`).toBeGreaterThanOrEqual(4.5);
      for (const c of COLORED) {
        expect(contrast(card[c], paper), `${c} on ${note}`).toBeGreaterThanOrEqual(3);
        expect(contrast(card[c], tint(card[c], paper, 0.15)), `${c} badge on ${note}`).toBeGreaterThanOrEqual(3);
      }
    }
  });
}
