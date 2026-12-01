import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import BoardProjects from '../../src/lib/overview/BoardProjects.svelte';
import { settled } from './components.helpers';

// The Omniboard's project filter (lib/overview/BoardProjects.svelte, ATM-796): each project shown or left out, with
// All and None; the projects left out are given and each change reported (the page keeps them in its address)

const projects = [
  { id: 'atm', name: 'Agentic Task Manager' },
  { id: 'compmd', name: 'CompMD' },
  { id: 'blog', name: 'Blog' },
];

function show(hidden: string[] = []) {
  const onchoose = vi.fn();
  const result = render(BoardProjects, { projects, hidden, onchoose });
  return { ...result, onchoose, button: result.container.querySelector('#board-projects') as HTMLElement };
}

/** Open the menu as the keyboard does (jsdom's pointer events carry no pointer type, which Bits UI's trigger reads) */
async function openMenu(button: HTMLElement) {
  button.focus();
  await fireEvent.keyDown(button, { key: 'Enter' });
  await settled();
}

describe('BoardProjects', () => {
  it('says what is shown: all projects, none, one by its name, or how many of them', () => {
    expect(show().button.textContent).toContain('All projects');
    expect(show(['atm', 'compmd', 'blog']).button.textContent).toContain('No projects');
    expect(show(['atm', 'blog']).button.textContent).toContain('CompMD');
    const { button } = show(['blog']);
    expect(button.textContent).toContain('2 of 3 projects');
    expect(button.getAttribute('data-hidden')).toBe('blog');
  });

  it('lists All, None, then each project, ticked when shown', async () => {
    const { button } = show(['compmd']);
    await openMenu(button);
    const choices = [...document.querySelectorAll<HTMLElement>('#board-projects-menu [data-choice]')];
    expect(choices.map((i) => i.dataset.choice)).toEqual(['all', 'none']);
    const items = [...document.querySelectorAll<HTMLElement>('#board-projects-menu [data-project]')];
    expect(items.map((i) => i.dataset.project)).toEqual(['atm', 'compmd', 'blog']);
    expect(items.map((i) => i.getAttribute('aria-checked'))).toEqual(['true', 'false', 'true']);
  });

  it('a project picked is left out, in the projects’ order; picked again, shown', async () => {
    const one = show(['blog']);
    await openMenu(one.button);
    await fireEvent.click(screen.getByRole('menuitemcheckbox', { name: 'Agentic Task Manager' }));
    expect(one.onchoose).toHaveBeenLastCalledWith(['atm', 'blog']);
    one.unmount();
    const two = show(['atm', 'blog']);
    await openMenu(two.button);
    await fireEvent.click(screen.getByRole('menuitemcheckbox', { name: 'Blog' }));
    expect(two.onchoose).toHaveBeenLastCalledWith(['atm']);
  });

  it('All shows every project, None leaves every one out', async () => {
    const { button, onchoose } = show(['atm']);
    await openMenu(button);
    await fireEvent.click(screen.getByRole('menuitem', { name: 'All' }));
    expect(onchoose).toHaveBeenLastCalledWith([]);
    await fireEvent.click(screen.getByRole('menuitem', { name: 'None' }));
    expect(onchoose).toHaveBeenLastCalledWith(['atm', 'compmd', 'blog']);
  });
});
