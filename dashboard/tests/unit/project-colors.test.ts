import { describe, expect, it } from 'vitest';
import {
  PROJECT_COLOR_COUNT,
  PROJECT_PALETTE,
  WORKSPACE_COLORS,
  ownProjectColor,
  projectColor,
  projectColors,
  workspaceColor,
} from '../../src/lib/project-colors';
import { idHash } from '../../src/lib/projects';

// ATM-795: a color for each project on the All projects board
describe('the projects’ colors', () => {
  const ids = ['atm', 'compmd', 'blog', 'notes', 'site'];

  it('each its own while the palette goes round; the same whatever order the projects load in', () => {
    const colors = projectColors(ids, {});
    expect(new Set(colors.values()).size).toBe(ids.length);
    for (const shuffled of [[...ids].reverse(), ['site', 'atm', 'notes', 'blog', 'compmd']])
      expect(projectColors(shuffled, {})).toEqual(colors);
  });

  it('a project keeps its monogram’s color unless one before it (by ID) has it', () => {
    const own = (id: string) => idHash(id) % PROJECT_COLOR_COUNT;
    // Two IDs whose own colors are the same: the first by ID keeps it, the other takes the next free one
    const all = Array.from({ length: 200 }, (_, i) => `p${i}`);
    const [a, b] = all.filter((id) => own(id) === own(all[0])).slice(0, 2);
    const colors = projectColors([b, a], {});
    expect(colors.get(a)).toBe(own(a));
    expect(colors.get(b)).not.toBe(own(a));
    expect(projectColors(['solo'], {}).get('solo')).toBe(own('solo'));
  });

  it('a pick is kept as picked, even one another project has; the others go round it; a bad pick is no pick', () => {
    const colors = projectColors(ids, { blog: 3, notes: 3 });
    expect([colors.get('blog'), colors.get('notes')]).toEqual([3, 3]);
    for (const id of ['atm', 'compmd', 'site']) expect(colors.get(id)).not.toBe(3);
    const bad = projectColors(['atm'], { atm: 99, other: 2 } as Record<string, number>);
    expect(bad.get('atm')).toBe(projectColors(['atm'], {}).get('atm'));
    expect(projectColors(['atm'], { atm: 1.5 }).get('atm')).toBe(projectColors(['atm'], {}).get('atm'));
  });

  it('more projects than colors: every color used once, then each its own again; none, nothing', () => {
    const many = Array.from({ length: PROJECT_COLOR_COUNT + 3 }, (_, i) => `project-${i}`);
    const colors = projectColors(many, {});
    expect(new Set(colors.values()).size).toBe(PROJECT_COLOR_COUNT);
    expect(projectColors([], {}).size).toBe(0);
  });

  // ATM-1075: the projects' own tokens, set by every theme and mode (tests/checks/project-palette.test.ts)
  it('an index is one of the eight project tokens, going round', () => {
    expect(PROJECT_PALETTE).toEqual(Array.from({ length: 8 }, (_, i) => `var(--project-${i + 1})`));
    expect(projectColor(0)).toBe('var(--project-1)');
    expect(projectColor(PROJECT_COLOR_COUNT + 1)).toBe('var(--project-2)');
    expect(projectColor(-1)).toBe('var(--project-8)');
  });

  it('a project’s own color is the palette’s at its ID’s hash, the same each time', () => {
    for (const id of ids) expect(ownProjectColor(id)).toBe(projectColor(idHash(id)));
    expect(ownProjectColor('atm')).toBe(ownProjectColor('atm'));
  });

  // ATM-846: a workspace's color by its name, the palette's in its order (atm-db's WORKSPACE_COLORS)
  it('a workspace’s color is the palette’s by its name; another name, or none, is none', () => {
    expect(WORKSPACE_COLORS).toHaveLength(PROJECT_COLOR_COUNT);
    WORKSPACE_COLORS.forEach((name, i) => expect(workspaceColor(name)).toBe(PROJECT_PALETTE[i]));
    expect(workspaceColor('blue')).toBe('var(--project-2)');
    for (const other of ['teal', 'Blue', '', undefined]) expect(workspaceColor(other)).toBeNull();
  });
});
