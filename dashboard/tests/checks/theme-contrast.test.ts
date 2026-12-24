// @vitest-environment node
// FR-3.4: text and chart colors are readable in every theme and mode. Reads the token values straight from the
// theme stylesheets and checks WCAG contrast ratios. Targets (docs/theme-validation.md):
//   text and muted text on every surface: 4.5:1 (AA); High contrast: 7:1 (AAA)
//   colored labels (badges, type/status colors) on their tint and on the surface: 3:1; High contrast: 4.5:1
//   text on accent buttons: 4.5:1; High contrast: 7:1
//   burndown lines on the surface: 3:1 (the series colors were also run through the dataviz palette validator)
import { describe, expect, it } from 'vitest';
import { THEMES } from '../../src/lib/appearance';
import { contrast, palette, rgb, scoped, tint } from './theme-tokens';

const COLORED = ['accent', 'green', 'yellow', 'red', 'purple', 'pink', 'orange', 'cyan'];

for (const { id } of THEMES) {
  for (const mode of ['dark', 'light'] as const) {
    describe(`${id} ${mode}`, () => {
      const t = palette(id, mode);
      const hc = id === 'high-contrast';
      const TEXT = hc ? 7 : 4.5;
      const LABEL = hc ? 4.5 : 3;
      // The Default theme predates these targets for labels; it is GitHub's palette and stays as it is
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
        // Filter count badges: text on a 15% text tint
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
    });
  }
}

// Themes that draw the board: on the board (its own --surface), the text, the headings (--board-ink) and the
// colored labels read like on the page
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

// A card's project chip (the All projects board's, ATM-1268): its name in the card's text on the card's surface, and
// its monogram as ProjectLogo mixes it (the project's color 60% into the text, on 22% into the surface), for every
// project color. The sticky notes are light paper on a dark page, so the chip takes the note's surface, not the page's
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

// The sticky notes are paper in both modes: inside a card, text reads at 4.5:1 and the colored labels at 3:1 on
// every note color, and on their badge's tint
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
