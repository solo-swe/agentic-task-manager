import { SvelteMap } from 'svelte/reactivity';
import type { ViewFile } from '$generated/api';

/** What a review page tells the crumb bar (ATM-1422): its files, the one in view, and how to show another */
export interface ShownFiles {
  files: ViewFile[];
  atFile: string | null;
  show: (path: string) => void;
}

/** The files of each review page open, by its review's reference: several, as the app keeps other tabs' pages */
export class ReviewFiles {
  #pages = new SvelteMap<string, ShownFiles>();

  of(review: string): ShownFiles | null {
    return this.#pages.get(review) ?? null;
  }

  hold(review: string, shown: ShownFiles): void {
    this.#pages.set(review, shown);
  }

  release(review: string): void {
    this.#pages.delete(review);
  }
}

export const reviewFiles = new ReviewFiles();
