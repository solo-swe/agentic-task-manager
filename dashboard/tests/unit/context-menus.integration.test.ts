import { describe, expect, it } from 'vitest';
import { menuTargetAt, TAB_ID_PREFIX } from '../../src/lib/context-menus';

// What a right-click is on (ATM-699, docs/tabs-and-navigation-design.md §4.5), read from the page: the selectors it
// asks of the element and its ancestors are the browser's to match, so this runs on a real DOM (jsdom). The menus
// themselves: context-menus.test.ts

/** A page with `html` in its body; the element `selector` finds */
function on(html: string, selector: string): Element {
  document.body.innerHTML = html;
  return document.querySelector(selector)!;
}

describe('what a right-click is on', () => {
  it.each([
    ['an input', '<input id="x">', '#x'],
    ['a text area', '<textarea id="x"></textarea>', '#x'],
    ['something editable', '<div contenteditable="true"><span id="x">t</span></div>', '#x'],
  ])('%s is text: the system’s menu', (_, html, selector) => {
    expect(menuTargetAt(on(html, selector), '/')).toEqual({ kind: 'text' });
  });

  it('selected text is a selection, on a link or a tab too; in a field it stays the field’s; spaces alone are none', () => {
    expect(menuTargetAt(on('<p id="x">hello</p>', '#x'), '/', 'hello')).toEqual({ kind: 'selection', text: 'hello' });
    const card = on('<div class="kanban-card" data-id="ATM-1"><span id="x">t</span></div>', '#x');
    expect(menuTargetAt(card, '/projects/a/kanban', 't')).toEqual({ kind: 'selection', text: 't' });
    expect(menuTargetAt(on('<input id="x">', '#x'), '/', 'typed')).toEqual({ kind: 'text' });
    expect(menuTargetAt(on('<p id="x">hello</p>', '#x'), '/', '  ')).toEqual({ kind: 'page' });
  });

  it('a title-bar tab, from anywhere inside it, by its ID', () => {
    const inside = on(`<div role="tab" id="${TAB_ID_PREFIX}t7"><span id="x">Name</span></div>`, '#x');
    expect(menuTargetAt(inside, '/')).toEqual({ kind: 'tab', id: 't7' });
    // Another strip's tab is not the window's
    expect(menuTargetAt(on('<div role="tab" id="review-tab-diffs"><b id="x">D</b></div>', '#x'), '/').kind).toBe(
      'page',
    );
  });

  it('a link, card or row to one of the dashboard’s pages, by the address it opens', () => {
    const card = on('<div class="kanban-card" data-id="ATM-1"><span id="x">t</span></div>', '#x');
    expect(menuTargetAt(card, '/projects/a/kanban')).toEqual({
      kind: 'link',
      address: '/projects/a/kanban?task=ATM-1',
    });
    const link = on('<a id="x" href="/projects/a/reviews/CR-7">CR-7</a>', '#x');
    expect(menuTargetAt(link, '/projects/a/list')).toEqual({ kind: 'link', address: '/projects/a/reviews/CR-7' });
  });

  it('a project where it is listed, by its ID; a link inside its card stays the link’s (ATM-845)', () => {
    const card = on(
      '<article data-project-menu="atm"><h3 id="name">ATM</h3><a id="link" href="/projects/atm/reviews/CR-1">CR-1</a></article>',
      '#name',
    );
    expect(menuTargetAt(card, '/projects')).toEqual({ kind: 'project', id: 'atm' });
    expect(menuTargetAt(document.querySelector('#link'), '/projects')).toEqual({
      kind: 'link',
      address: '/projects/atm/reviews/CR-1',
    });
    // Its chip on a task's card is the project's, not the card's task
    const chip = on(
      '<div class="task-card" data-id="ATM-1"><button data-project-menu="atm"><span id="x">ATM</span></button></div>',
      '#x',
    );
    expect(menuTargetAt(chip, '/board')).toEqual({ kind: 'project', id: 'atm' });
    // WebKit selects the word a right-click lands on: on a project's button that is no selection of the user's; text
    // selected elsewhere in its card still is
    expect(menuTargetAt(chip, '/board', 'ATM')).toEqual({ kind: 'project', id: 'atm' });
    const text = on('<article data-project-menu="atm"><p id="x">Sprint 4</p></article>', '#x');
    expect(menuTargetAt(text, '/projects', 'Sprint')).toEqual({ kind: 'selection', text: 'Sprint' });
  });

  it('a workspace’s mark or ⋯ entry, by its ID, whatever WebKit selected under the click (ATM-884)', () => {
    const mark = on('<button data-workspace-menu="work"><span id="x">💼</span></button>', '#x');
    expect(menuTargetAt(mark, '/')).toEqual({ kind: 'workspace', id: 'work' });
    expect(menuTargetAt(mark, '/', 'Work')).toEqual({ kind: 'workspace', id: 'work' });
  });

  it('anything else is the page; nothing at all too', () => {
    expect(menuTargetAt(on('<p id="x">hi</p>', '#x'), '/')).toEqual({ kind: 'page' });
    expect(menuTargetAt(null, '/')).toEqual({ kind: 'page' });
  });
});
