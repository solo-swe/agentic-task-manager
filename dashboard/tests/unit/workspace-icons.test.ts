import { describe, expect, it } from 'vitest';
import list from '../../../crates/atm-common/schema/workspace-icons.json';
import { iconLabel, WORKSPACE_ICONS, workspaceIcon } from '../../src/lib/workspaces/workspace-icons';

// The workspace icons (lib/workspaces/workspace-icons.ts, ATM-885): the page's copy of atm's list, with their drawings

describe('the workspace icons', () => {
  it('are atm’s list exactly, in its order: atm accepts what the page draws, and nothing else', () => {
    expect([...WORKSPACE_ICONS.keys()]).toEqual(list.icons);
  });

  it('each is a drawing: SVG elements with their attributes', () => {
    for (const [name, drawing] of WORKSPACE_ICONS) {
      expect(drawing.length, name).toBeGreaterThan(0);
      for (const [tag, attrs] of drawing) {
        expect(['path', 'circle', 'rect', 'line', 'polyline', 'polygon', 'ellipse'], name).toContain(tag);
        expect(typeof attrs, name).toBe('object');
      }
    }
  });

  it('an icon’s drawing by its name; none for anything else (an emoji from before, nothing)', () => {
    expect(workspaceIcon('rocket')).toBe(WORKSPACE_ICONS.get('rocket'));
    for (const not of ['💼', 'Rocket', 'alarm-clock-off', '', undefined, null]) expect(workspaceIcon(not)).toBeNull();
  });

  it('a name for people', () => {
    expect(iconLabel('briefcase')).toBe('Briefcase');
    expect(iconLabel('building-2')).toBe('Building 2');
    expect(iconLabel('flask-conical')).toBe('Flask conical');
  });
});
