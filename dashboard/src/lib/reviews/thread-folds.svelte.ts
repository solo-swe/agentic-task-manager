import { SvelteMap } from 'svelte/reactivity';
import { isResolved } from './page';
import type { Chain } from './types';

/** A review's threads, each collapsed or open as the reader left it */
export class ThreadFolds {
  readonly #chosen = new SvelteMap<string, boolean>();

  /** Whether `chain` is shown collapsed */
  collapsed(chain: Chain): boolean {
    return this.#chosen.get(chain.id) ?? isResolved(chain);
  }

  /** `chain` collapsed if it was open, opened if it was collapsed */
  toggle(chain: Chain): void {
    this.#chosen.set(chain.id, !this.collapsed(chain));
  }

  /** `chain` opened, whatever it was (its mark in the document clicked) */
  open(chain: Chain): void {
    this.#chosen.set(chain.id, false);
  }

  /** Every one of `chains` collapsed (`collapsed`) or opened */
  setAll(chains: readonly Chain[], collapsed: boolean): void {
    for (const chain of chains) this.#chosen.set(chain.id, collapsed);
  }
}

// eslint-disable-next-line svelte/prefer-svelte-reactivity
const byReview = new Map<string, ThreadFolds>();

/** Review `reference`'s folds: the same ones each time it is asked for while the page is open */
export function foldsFor(reference: string): ThreadFolds {
  let folds = byReview.get(reference);
  if (!folds) {
    folds = new ThreadFolds();
    byReview.set(reference, folds);
  }
  return folds;
}
