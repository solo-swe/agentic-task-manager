import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Autosaver, BoxPlace } from '../../src/lib/reviews/autosave';
import {
  autosaveUnsent,
  forgetAllUnsent,
  forgetUnsent,
  keepsUnsent,
  leaveUnsent,
  openUnsent,
  resumeUnsent,
  unsent,
  unsentKeys,
} from '../../src/lib/reviews/unsent';

// What is being written and not sent, kept outside its box (lib/reviews/unsent.ts, ATM-732)

function box(value = '') {
  const el = document.createElement('textarea');
  el.value = value;
  document.body.append(el);
  return el;
}
const settle = () => new Promise((r) => queueMicrotask(() => r(null)));

afterEach(() => {
  forgetAllUnsent();
  document.body.innerHTML = '';
});

describe('keepsUnsent', () => {
  it('keeps the text, the cursor and the focus as they change', () => {
    const el = box();
    keepsUnsent('reply:c1')(el);
    el.focus();
    el.value = 'Half';
    el.dispatchEvent(new Event('input'));
    el.setSelectionRange(2, 3);
    el.dispatchEvent(new Event('select'));
    expect(unsent('reply:c1')).toEqual({ text: 'Half', start: 2, end: 3, focused: true, picked: null });
  });

  it('nothing is kept for an empty box; emptied, what was kept goes', () => {
    const el = box();
    keepsUnsent('reply:c1')(el);
    el.dispatchEvent(new Event('focus'));
    expect(unsent('reply:c1')).toBeUndefined();
    el.value = 'x';
    el.dispatchEvent(new Event('input'));
    expect(unsent('reply:c1')).toBeDefined();
    el.value = '';
    el.dispatchEvent(new Event('input'));
    expect(unsent('reply:c1')).toBeUndefined();
  });

  it('a box made again with what was kept gets its cursor and, only if it had it, the focus; not focused anew', () => {
    const focus = vi.fn();
    keepsUnsent('reply:c1')(box());
    const first = document.querySelector('textarea')!;
    first.focus();
    first.value = 'Half a reply';
    first.setSelectionRange(4, 4);
    first.dispatchEvent(new Event('input'));
    // Removed while it had the focus: kept as focused
    first.remove();
    const again = box('Half a reply');
    keepsUnsent('reply:c1', focus)(again);
    expect(document.activeElement).toBe(again);
    expect([again.selectionStart, again.selectionEnd]).toEqual([4, 4]);
    expect(focus).not.toHaveBeenCalled();
  });

  it('a blur while the box stays on the page counts: made again, it doesn’t take the focus', async () => {
    const el = box();
    keepsUnsent('comment:a.rs')(el);
    el.focus();
    el.value = 'Later';
    el.dispatchEvent(new Event('input'));
    const other = box();
    other.focus();
    await settle();
    expect(unsent('comment:a.rs')?.focused).toBe(false);
    el.remove();
    const again = box('Later');
    keepsUnsent('comment:a.rs')(again);
    expect(document.activeElement).toBe(other);
  });

  it('a box just opened (nothing kept, or another text) is focused by the focus given, its cleanup called', () => {
    const undo = vi.fn();
    const focus = vi.fn(() => undo);
    const detach = keepsUnsent('reply:c1', focus)(box());
    expect(focus).toHaveBeenCalledTimes(1);
    detach();
    expect(undo).toHaveBeenCalled();
    // Something kept for another text: a box opened anew, not the one remade
    const el = box('kept');
    keepsUnsent('reply:c2')(el);
    el.dispatchEvent(new Event('input'));
    keepsUnsent('reply:c2', focus)(box('other'));
    expect(focus).toHaveBeenCalledTimes(2);
  });

  it('detached, it no longer keeps anything', () => {
    const el = box();
    const detach = keepsUnsent('reply:c1')(el);
    detach();
    el.value = 'after';
    el.dispatchEvent(new Event('input'));
    expect(unsent('reply:c1')).toBeUndefined();
  });
});

describe('kept as drafts as it is typed (ATM-883)', () => {
  /** A saver that records what the boxes told it */
  function fakeSaver() {
    const told: string[] = [];
    const saver = {
      changed: (key: string, place: BoxPlace, text: string) => told.push(`changed ${key} ${place.kind} ${text}`),
      drop: (key: string) => told.push(`drop ${key}`),
      resume: (key: string, id: string) => told.push(`resume ${key} ${id}`),
      flush: async () => void told.push('flush'),
    } as unknown as Autosaver;
    return { saver, told };
  }
  const onLines: BoxPlace = { kind: 'comment', path: 'a.rs', picked: { side: 'new', lines: [2, 2], quote: 'x' } };

  it('a box that says where its comment goes tells the saver as it is typed, and keeps its lines', () => {
    const { saver, told } = fakeSaver();
    autosaveUnsent(saver);
    const el = box();
    keepsUnsent('comment:a.rs', undefined, () => onLines)(el);
    el.value = 'Rename';
    el.dispatchEvent(new Event('input'));
    expect(told).toEqual(['changed comment:a.rs comment Rename']);
    expect(unsent('comment:a.rs')?.picked).toEqual(onLines.kind === 'comment' ? onLines.picked : null);
    // Emptied: told, with no text (the saver drops it)
    el.value = '';
    el.dispatchEvent(new Event('input'));
    expect(told.at(-1)).toBe('changed comment:a.rs comment ');
  });

  it('a box saying nowhere (none, or null: nothing picked yet) tells the saver nothing', () => {
    const { saver, told } = fakeSaver();
    autosaveUnsent(saver);
    for (const [key, place] of [
      ['reply:c1', undefined],
      ['comment:b.rs', () => null],
    ] as const) {
      const el = box();
      keepsUnsent(key, undefined, place)(el);
      el.value = 'x';
      el.dispatchEvent(new Event('input'));
    }
    expect(told).toEqual([]);
  });

  it('forgetting a box drops its draft; without a saver, it is kept in the page only', () => {
    const { saver, told } = fakeSaver();
    autosaveUnsent(saver);
    forgetUnsent('reply:c1');
    expect(told).toEqual(['drop reply:c1']);
    autosaveUnsent(null);
    const el = box();
    keepsUnsent('reply:c2', undefined, () => ({ kind: 'reply', to: 'c2' }))(el);
    el.value = 'Only here';
    el.dispatchEvent(new Event('input'));
    expect(told).toEqual(['drop reply:c1']);
    expect(unsent('reply:c2')?.text).toBe('Only here');
  });

  it('an unfinished draft found on opening seeds its box (its text, cursor at the end, lines), unless the page kept newer', () => {
    const { saver, told } = fakeSaver();
    autosaveUnsent(saver);
    resumeUnsent('comment:a.rs', 'd2', onLines, 'Half a thought');
    expect(unsent('comment:a.rs')).toEqual({
      text: 'Half a thought',
      start: 14,
      end: 14,
      focused: false,
      picked: { side: 'new', lines: [2, 2], quote: 'x' },
    });
    // What the page still holds (typed since that draft was saved) wins; the saver goes on with the draft
    const el = box();
    keepsUnsent('reply:c1')(el);
    el.value = 'Newer text';
    el.dispatchEvent(new Event('input'));
    resumeUnsent('reply:c1', 'd3', { kind: 'reply', to: 'c1' }, 'Older');
    expect(unsent('reply:c1')?.text).toBe('Newer text');
    expect(told).toEqual(['resume comment:a.rs d2', 'resume reply:c1 d3']);
  });

  it('the same review’s page again keeps what was typed on it; another review’s starts with none', () => {
    openUnsent('r1');
    const el = box();
    keepsUnsent('reply:c1')(el);
    el.value = 'Mine';
    el.dispatchEvent(new Event('input'));
    openUnsent('r1');
    expect(unsent('reply:c1')?.text).toBe('Mine');
    openUnsent('r2');
    expect(unsent('reply:c1')).toBeUndefined();
  });

  it('the page leaving saves what waits with its own saver, and lets go of it; never the next page’s', () => {
    const mine = fakeSaver();
    const next = fakeSaver();
    autosaveUnsent(mine.saver);
    leaveUnsent(mine.saver);
    expect(mine.told).toEqual(['flush']);
    forgetUnsent('reply:c1');
    expect(mine.told).toEqual(['flush']);
    // The next page's saver set before the last one's leave: it stays
    autosaveUnsent(next.saver);
    leaveUnsent(mine.saver);
    forgetUnsent('reply:c1');
    expect(next.told).toEqual(['drop reply:c1']);
    leaveUnsent(null);
    expect(next.told).toEqual(['drop reply:c1']);
  });
});

describe('forgetting', () => {
  it('one key, or all of them (the review’s page gone)', () => {
    for (const key of ['reply:c1', 'comment:a.rs']) {
      const el = box();
      keepsUnsent(key)(el);
      el.value = key;
      el.dispatchEvent(new Event('input'));
    }
    expect(unsentKeys().sort()).toEqual(['comment:a.rs', 'reply:c1']);
    forgetUnsent('reply:c1');
    expect(unsentKeys()).toEqual(['comment:a.rs']);
    forgetAllUnsent();
    expect(unsentKeys()).toEqual([]);
  });
});
