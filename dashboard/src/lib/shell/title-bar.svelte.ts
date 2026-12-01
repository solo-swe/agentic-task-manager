// What a page puts in the app's title bar (ATM-830): in the tab-focused layout the window's title bar carries the tab's
// own bar (its sub-tabs, a review's or a document's title and actions), so the tab's content starts right under it.
//
// A portal: the page draws its part where it is, in one element (InTitleBar), and that element is moved into the title
// bar (AppTitleBar). The part stays the page's: it updates and goes away with the page, in the page's order, never
// drawn by the bar from a page that is going (a document closed a moment before its page is). The bar only holds the
// elements, in the order they came, and takes them in again when it is drawn anew.
import { untrack } from 'svelte';
import { inApp } from '../api/http';
import { dashboard } from '../state.svelte';

export interface TitleBarPart {
  id: number;
  element: HTMLElement;
  /** The page's own title and actions, drawn in the title's place: the bar's own title isn't shown with it */
  replacesTitle: boolean;
}

class TitleBarParts {
  parts = $state.raw<TitleBarPart[]>([]);
  #next = 1;

  /** `element` in the bar until the function answered is called: then it is taken out of the bar and removed (a page
   * removed as a whole removes only what is still in its place) */
  add(element: HTMLElement, replacesTitle = false): () => void {
    const part = { id: this.#next++, element, replacesTitle };
    // Called from an effect: what is there already isn't what it depends on (else it adds itself again and again)
    this.parts = [...untrack(() => this.parts), part];
    return () => {
      this.parts = untrack(() => this.parts).filter((p) => p !== part);
      element.remove();
    };
  }

  /** Whether a part takes the title's place */
  get titleReplaced(): boolean {
    return this.parts.some((p) => p.replacesTitle);
  }

  /** The bar's place for the parts (an attachment): each part's element in it, in order */
  host = (container: HTMLElement) => {
    for (const part of this.parts) if (part.element.parentNode !== container) container.append(part.element);
  };
}

export const titleBar = new TitleBarParts();

/** Whether the app's title bar carries the pages' bars: the app, tab-focused */
export function hostsPageBars(): boolean {
  return inApp && dashboard.withSidebar;
}
