import { beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything, shownTabs } from '../../src/lib/customization';

// The customization as the page holds it (lib/customization.svelte.ts, ATM-903): atm's (lib/api/customization,
// stubbed) over the page's copy (lib/prefs, stubbed), a change shown at once and sent from the revision read
const fake = vi.hoisted(() => ({
  stored: {} as Record<string, unknown>,
  written: [] as [string, unknown][],
  load: vi.fn(),
  save: vi.fn(),
}));
vi.mock('../../src/lib/prefs', () => ({
  readStored: (key: string) => fake.stored[key] ?? {},
  writeStored: (key: string, value: unknown) => fake.written.push([key, value]),
}));
vi.mock('../../src/lib/api/customization', () => ({ loadCustomization: fake.load, saveCustomization: fake.save }));

fake.stored['atm-dashboard:customization'] = everything();
const { CUSTOMIZATION_COPY_KEY, customization } = await import('../../src/lib/customization.svelte');

const minimal = defaultCustomization();
const flush = () => new Promise((resolve) => setTimeout(resolve));

beforeEach(() => {
  fake.written = [];
  fake.load.mockReset();
  fake.save.mockReset();
  customization.problem = null;
});

describe('the customization the page holds', () => {
  it('starts from the page’s copy', () => {
    expect(CUSTOMIZATION_COPY_KEY).toBe('atm-dashboard:customization');
    expect(customization.value).toEqual(everything());
  });

  it('atm’s, once read, over the copy, which keeps it; nothing read keeps what it has', async () => {
    fake.load.mockResolvedValueOnce(null);
    await customization.load();
    expect(customization.value).toEqual(everything());
    expect(fake.written).toEqual([]);
    fake.load.mockResolvedValueOnce({ customization: minimal, revision: 'r1' });
    await customization.load();
    expect(customization.value).toEqual(minimal);
    expect(fake.written).toEqual([[CUSTOMIZATION_COPY_KEY, minimal]]);
  });

  it('a change shows at once, is sent from the revision read, and what atm kept is taken with its revision', async () => {
    fake.load.mockResolvedValueOnce({ customization: minimal, revision: 'r1' });
    await customization.load();
    const next = everything();
    let shownWhileSent: unknown;
    fake.save.mockImplementationOnce(async () => {
      shownWhileSent = customization.value;
      return { ok: true, kept: { customization: next, revision: 'r2' } };
    });
    expect(await customization.change(next)).toBe(true);
    expect(shownWhileSent).toBe(next);
    expect(fake.save).toHaveBeenCalledWith(next, 'r1');
    fake.save.mockResolvedValueOnce({ ok: true, kept: { customization: minimal, revision: 'r3' } });
    await customization.change(minimal);
    expect(fake.save).toHaveBeenLastCalledWith(minimal, 'r2');
    expect(customization.problem).toBeNull();
  });

  it('a conflict says so and reads atm’s again; another refusal says why and keeps the change shown', async () => {
    const theirs = { ...minimal, timeline_strip: true };
    fake.save.mockResolvedValueOnce({ ok: false, conflict: true, message: 'changed' });
    fake.load.mockResolvedValueOnce({ customization: theirs, revision: 'r9' });
    expect(await customization.change(everything())).toBe(false);
    expect(customization.problem).toMatch(/another window/);
    expect(customization.value).toEqual(theirs);
    fake.save.mockResolvedValueOnce({ ok: false, conflict: false, message: 'too large' });
    expect(await customization.change(everything())).toBe(false);
    expect(customization.problem).toMatch(/couldn’t be kept: too large/);
    expect(shownTabs(customization.value.project_view)).toHaveLength(10);
  });

  it('changes go one at a time, each from the revision the one before left; one a newer replaced isn’t sent', async () => {
    fake.load.mockResolvedValueOnce({ customization: minimal, revision: 'r1' });
    await customization.load();
    const answers: ((revision: string) => void)[] = [];
    fake.save.mockImplementation(
      (c: unknown) =>
        new Promise((resolve) =>
          answers.push((revision) => resolve({ ok: true, kept: { customization: c, revision } })),
        ),
    );
    const a = { ...minimal, timeline_strip: true };
    const b = { ...everything(), timeline_strip: false };
    const c = everything();
    const sent = [customization.change(a)];
    await flush();
    sent.push(customization.change(b), customization.change(c));
    await flush();
    // The first on its way; the others shown, waiting
    expect(fake.save.mock.calls).toEqual([[a, 'r1']]);
    expect(customization.value).toBe(c);
    answers[0]('r2');
    await flush();
    // Its answer doesn't show over the newer change; the last goes from its revision, the middle one never
    expect(customization.value).toBe(c);
    expect(fake.save.mock.calls).toEqual([
      [a, 'r1'],
      [c, 'r2'],
    ]);
    answers[1]('r3');
    expect(await Promise.all(sent)).toEqual([true, true, true]);
    expect(customization.value).toEqual(c);
    expect(fake.written.at(-1)).toEqual([CUSTOMIZATION_COPY_KEY, c]);
    fake.save.mockReset();
  });

  it('on a conflict, the changes made meanwhile are dropped too, not sent over the other window’s', async () => {
    let answer: (value: unknown) => void = () => {};
    fake.save.mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
    fake.load.mockResolvedValueOnce({ customization: minimal, revision: 'r5' });
    const first = customization.change(everything());
    await flush();
    const second = customization.change({ ...everything(), timeline_strip: false });
    answer({ ok: false, conflict: true, message: 'changed' });
    expect(await Promise.all([first, second])).toEqual([false, false]);
    expect(fake.save).toHaveBeenCalledTimes(1);
    expect(customization.value).toEqual(minimal);
  });

  it('the dialog opens at a view, the default project view unless named, and closes', () => {
    customization.open();
    expect(customization.editing).toEqual({ kind: 'default' });
    customization.open({ kind: 'project', workspace: 'w', project: 'p' });
    expect(customization.editing).toEqual({ kind: 'project', workspace: 'w', project: 'p' });
    customization.close();
    expect(customization.editing).toBeNull();
  });
});
