import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Autosaver, type AutosaveStore, type BoxPlace } from '../../src/lib/reviews/autosave';

// ATM-883: what a box holds, kept as an unfinished draft as it is typed

const reply: BoxPlace = { kind: 'reply', to: 'c1' };
const onLines: BoxPlace = { kind: 'comment', path: 'a.rs', picked: { side: 'new', lines: [2, 3], quote: 'x' } };

/** A store that records what it was asked, answering each add with the next ID (or `refuse`) */
function fakeStore(refuse = false) {
  const calls: string[] = [];
  let n = 0;
  let updates = true;
  const store: AutosaveStore = {
    add: async (place, body) => {
      calls.push(`add ${place.kind} ${body}`);
      return refuse ? null : `d${++n}`;
    },
    update: async (id, body) => {
      calls.push(`update ${id} ${body}`);
      return updates;
    },
    remove: async (id) => {
      calls.push(`remove ${id}`);
    },
  };
  return { store, calls, failUpdates: () => (updates = false) };
}

/** Every timer due run, and every save they started done */
async function settle(ms = 1000) {
  await vi.advanceTimersByTimeAsync(ms);
}

describe('Autosaver', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('saves once typing pauses, not at each keystroke, then updates the same draft', async () => {
    const { store, calls } = fakeStore();
    const saver = new Autosaver(store, 800);
    saver.changed('reply:c1', reply, 'H');
    await settle(300);
    saver.changed('reply:c1', reply, 'Hi');
    await settle(300);
    saver.changed('reply:c1', reply, 'Hi there');
    await settle(799);
    expect(calls).toEqual([]);
    await settle(1);
    expect(calls).toEqual(['add reply Hi there']);
    expect(saver.draftOf('reply:c1')).toBe('d1');
    saver.changed('reply:c1', reply, 'Hi there, again');
    await settle();
    expect(calls).toEqual(['add reply Hi there', 'update d1 Hi there, again']);
  });

  it('saves nothing for the same text, nor for an empty or blank box', async () => {
    const { store, calls } = fakeStore();
    const saver = new Autosaver(store, 800);
    saver.changed('reply:c1', reply, '   ');
    await settle();
    expect(calls).toEqual([]);
    saver.changed('reply:c1', reply, 'Same');
    await settle();
    saver.changed('reply:c1', reply, 'Same');
    await settle();
    expect(calls).toEqual(['add reply Same']);
  });

  it('emptied, sent or canceled (drop): its draft removed, and a pause that was waiting saves nothing', async () => {
    const { store, calls } = fakeStore();
    const saver = new Autosaver(store, 800);
    saver.changed('comment:a.rs', onLines, 'Rename');
    await settle();
    saver.changed('comment:a.rs', onLines, '');
    await settle();
    expect(calls).toEqual(['add comment Rename', 'remove d1']);
    expect(saver.draftOf('comment:a.rs')).toBeNull();
    // Typed again, then dropped before the pause: never added
    saver.changed('comment:a.rs', onLines, 'Again');
    saver.drop('comment:a.rs');
    await settle();
    expect(calls).toEqual(['add comment Rename', 'remove d1']);
    // Dropping a box never saved does nothing
    saver.drop('reply:c9');
    await settle();
    expect(calls).toHaveLength(2);
  });

  it('dropped while its first save is on its way: removed once it is in, never left behind', async () => {
    let answer: (id: string) => void = () => {};
    const calls: string[] = [];
    const store: AutosaveStore = {
      add: (_place, body) => {
        calls.push(`add ${body}`);
        return new Promise((resolve) => (answer = resolve));
      },
      update: async () => true,
      remove: async (id) => void calls.push(`remove ${id}`),
    };
    const saver = new Autosaver(store, 800);
    saver.changed('reply:c1', reply, 'Sent soon');
    await settle();
    saver.drop('reply:c1');
    await settle();
    expect(calls).toEqual(['add Sent soon']);
    answer('d4');
    await settle();
    expect(calls).toEqual(['add Sent soon', 'remove d4']);
  });

  it('keeps going on with a draft found as the page opened (resume)', async () => {
    const { store, calls } = fakeStore();
    const saver = new Autosaver(store, 800);
    saver.resume('reply:c1', 'd7', reply, 'Half');
    expect(saver.draftOf('reply:c1')).toBe('d7');
    saver.changed('reply:c1', reply, 'Half');
    await settle();
    expect(calls).toEqual([]);
    saver.changed('reply:c1', reply, 'Half done');
    await settle();
    expect(calls).toEqual(['update d7 Half done']);
    saver.drop('reply:c1');
    await settle();
    expect(calls).toEqual(['update d7 Half done', 'remove d7']);
  });

  it('the page leaving (flush): what waits for its pause is saved at once', async () => {
    const { store, calls } = fakeStore();
    const saver = new Autosaver(store, 800);
    saver.changed('reply:c1', reply, 'Quick');
    saver.changed('comment:a.rs', onLines, 'Also');
    const done = saver.flush();
    await vi.advanceTimersByTimeAsync(0);
    await done;
    expect(calls.sort()).toEqual(['add comment Also', 'add reply Quick']);
    // Nothing more once the pauses would have ended
    await settle();
    expect(calls).toHaveLength(2);
  });

  it('a draft gone (sent from another tab) is added again; a store that refuses leaves the box to try again', async () => {
    const gone = fakeStore();
    const saver = new Autosaver(gone.store, 800);
    saver.resume('reply:c1', 'd3', reply, 'Old');
    gone.failUpdates();
    saver.changed('reply:c1', reply, 'Newer');
    await settle();
    expect(gone.calls).toEqual(['update d3 Newer', 'add reply Newer']);
    expect(saver.draftOf('reply:c1')).toBe('d1');

    const refusing = fakeStore(true);
    const again = new Autosaver(refusing.store, 800);
    again.changed('reply:c1', reply, 'One');
    await settle();
    again.changed('reply:c1', reply, 'One two');
    await settle();
    expect(refusing.calls).toEqual(['add reply One', 'add reply One two']);
    expect(again.draftOf('reply:c1')).toBeNull();
  });

  it('a store that throws keeps the saver going', async () => {
    const calls: string[] = [];
    let fail = true;
    const store: AutosaveStore = {
      add: async (_place, body) => {
        calls.push(`add ${body}`);
        if (fail) throw new Error('offline');
        return 'd1';
      },
      update: async () => true,
      remove: async () => {},
    };
    const saver = new Autosaver(store, 800);
    saver.changed('reply:c1', reply, 'One');
    await settle();
    fail = false;
    saver.changed('reply:c1', reply, 'One two');
    await settle();
    expect(calls).toEqual(['add One', 'add One two']);
    expect(saver.draftOf('reply:c1')).toBe('d1');
  });

  it('boxes are kept apart: each its own draft and pause', async () => {
    const { store, calls } = fakeStore();
    const saver = new Autosaver(store, 800);
    saver.changed('reply:c1', reply, 'A');
    await settle(500);
    saver.changed('comment:a.rs', onLines, 'B');
    await settle(300);
    expect(calls).toEqual(['add reply A']);
    await settle(500);
    expect(calls).toEqual(['add reply A', 'add comment B']);
    saver.drop('reply:c1');
    await settle();
    expect(saver.draftOf('comment:a.rs')).toBe('d2');
    expect(calls.at(-1)).toBe('remove d1');
  });
});
