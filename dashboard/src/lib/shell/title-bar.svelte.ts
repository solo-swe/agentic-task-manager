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

  add(element: HTMLElement, replacesTitle = false): () => void {
    const part = { id: this.#next++, element, replacesTitle };
    this.parts = [...untrack(() => this.parts), part];
    return () => {
      this.parts = untrack(() => this.parts).filter((p) => p !== part);
      element.remove();
    };
  }

  get titleReplaced(): boolean {
    return this.parts.some((p) => p.replacesTitle);
  }

  host = (container: HTMLElement) => {
    for (const part of this.parts) if (part.element.parentNode !== container) container.append(part.element);
  };
}

export const titleBar = new TitleBarParts();

/** Whether the app's title bar carries the pages' bars: the app, tab-focused */
export function hostsPageBars(): boolean {
  return inApp && dashboard.withSidebar;
}
