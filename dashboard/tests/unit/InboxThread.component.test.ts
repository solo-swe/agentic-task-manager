import { clearMocks, mockConvertFileSrc, mockIPC } from '@tauri-apps/api/mocks';
import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { InboxItem } from '../../src/lib/api/inbox';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import InboxThread from '../../src/lib/inbox/InboxThread.svelte';

// An inbox item's thread and reply box (ATM-812, docs/inbox-replies-design.md §6)

const replyToItem = vi.fn();
vi.mock('../../src/lib/api/inbox', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/inbox')>()),
  replyToItem: (...args: unknown[]) => replyToItem(...args),
}));
// In the app, where a draft is kept on its tab
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));

const item: InboxItem = {
  id: 'IN-14',
  text: 'Omniboard: filter by projects',
  state: 'created',
  open_questions: ['r1'],
  waiting_on_requester: true,
  replies: [
    { id: 'r1', kind: 'question', body: 'Remembered per browser, or per project?', by: 'claude:a', open: true },
    { id: 'r2', kind: 'note', body: 'One task, **ATM-796**.', by: 'claude:a' },
  ],
};

describe('InboxThread', () => {
  beforeEach(() => {
    // The app's IPC and its asset scheme (CompMD loads its runtime from there)
    mockIPC(() => null);
    mockConvertFileSrc('macos');
    sessionStorage.clear();
    appTabs.start('/projects/p1/inbox');
    replyToItem.mockReset();
    replyToItem.mockResolvedValue({ ok: true, body: {} });
  });
  afterEach(() => {
    vi.clearAllMocks();
    clearMocks();
  });

  it('each reply with its kind, who, and whether a question is answered; the text as Markdown', () => {
    const { container } = render(InboxThread, { item, project: 'p1', onchanged: async () => true });
    const replies = [...container.querySelectorAll<HTMLElement>('.inbox-reply')];
    expect(replies.map((r) => r.dataset.reply)).toEqual(['r1', 'r2']);
    expect(replies[0].querySelector('.inbox-reply-kind')).toHaveTextContent('question, open');
    expect(replies[0]).toHaveAttribute('data-open', 'true');
    expect(replies[1].querySelector('.inbox-reply-kind')).toHaveTextContent('note');
    expect(replies[1]).toHaveTextContent('claude:a');
  });

  it('the box offers a note, a question and an answer to the open question; an answer names it', async () => {
    const onchanged = vi.fn(async () => true);
    const { container } = render(InboxThread, { item, project: 'p1', onchanged });
    const select = container.querySelector<HTMLSelectElement>('.inbox-reply-kind-choice')!;
    expect([...select.options].map((o) => o.textContent)).toEqual(['Note', 'Question', 'Answer r1']);
    await fireEvent.change(select, { target: { value: 'answer:r1' } });
    const text = container.querySelector<HTMLTextAreaElement>('.inbox-reply-text')!;
    await fireEvent.input(text, { target: { value: ' Per browser. ' } });
    // Enter sends; the box empties once it is made
    await fireEvent.keyDown(text, { key: 'Enter' });
    await vi.waitFor(() => expect(onchanged).toHaveBeenCalled());
    expect(replyToItem).toHaveBeenCalledWith('p1', 'IN-14', { kind: 'answer', answers: 'r1', body: 'Per browser.' });
    await vi.waitFor(() => expect(text.value).toBe(''));
    expect(select.value).toBe('note');
  });

  it('⇧Enter is a new line, not a send; an empty reply sends nothing; a refused one keeps the text', async () => {
    const { container } = render(InboxThread, { item, project: 'p1', onchanged: async () => false });
    const text = container.querySelector<HTMLTextAreaElement>('.inbox-reply-text')!;
    await fireEvent.keyDown(text, { key: 'Enter' });
    expect(replyToItem).not.toHaveBeenCalled();
    expect(container.querySelector('.inbox-reply-send')).toBeDisabled();
    await fireEvent.input(text, { target: { value: 'A note' } });
    await fireEvent.keyDown(text, { key: 'Enter', shiftKey: true });
    expect(replyToItem).not.toHaveBeenCalled();
    await fireEvent.click(container.querySelector('.inbox-reply-send')!);
    await vi.waitFor(() => expect(replyToItem).toHaveBeenCalledWith('p1', 'IN-14', { kind: 'note', body: 'A note' }));
    expect(text.value).toBe('A note');
  });

  it('a decided item offers no question; with no replies, only the box', () => {
    const decided = { ...item, state: 'discarded' as const, open_questions: [], replies: [] };
    const { container } = render(InboxThread, { item: decided, project: 'p1', onchanged: async () => true });
    expect(container.querySelectorAll('.inbox-reply')).toHaveLength(0);
    const select = container.querySelector<HTMLSelectElement>('.inbox-reply-kind-choice')!;
    expect([...select.options].map((o) => o.value)).toEqual(['note']);
  });

  it('a draft left on its tab comes back with its kind', async () => {
    const first = render(InboxThread, { item, project: 'p1', onchanged: async () => true });
    const text = first.container.querySelector<HTMLTextAreaElement>('.inbox-reply-text')!;
    await fireEvent.change(first.container.querySelector('.inbox-reply-kind-choice')!, {
      target: { value: 'question' },
    });
    await fireEvent.input(text, { target: { value: 'Half asked' } });
    first.unmount();
    const again = render(InboxThread, { item, project: 'p1', onchanged: async () => true });
    expect(again.container.querySelector<HTMLTextAreaElement>('.inbox-reply-text')!.value).toBe('Half asked');
    expect(again.container.querySelector<HTMLSelectElement>('.inbox-reply-kind-choice')!.value).toBe('question');
  });
});
