/** What printing reads and changes of the page: its root (the mode) and its window (the dialog, its events) */
export interface PrintPage {
  root: HTMLElement;
  view: Pick<Window, 'print' | 'addEventListener' | 'removeEventListener' | 'requestAnimationFrame'>;
  /** The app's print command (`print_window`), in the app; the browser's own dialog otherwise */
  printWindow?: () => Promise<void>;
}

const OVER = ['afterprint', 'pointerdown', 'keydown'] as const;

/** Print `target`, a document viewer, alone: nothing while another print is being made */
export async function printDocument(target: HTMLElement, page: PrintPage): Promise<void> {
  const { root, view } = page;
  if (root.querySelector('[data-print-root]')) return;
  const mode = root.dataset.mode;
  target.dataset.printRoot = '';
  root.dataset.mode = 'light';
  const restore = () => {
    for (const type of OVER) view.removeEventListener(type, restore, true);
    delete target.dataset.printRoot;
    if (mode === undefined) delete root.dataset.mode;
    else root.dataset.mode = mode;
  };
  for (const type of OVER) view.addEventListener(type, restore, true);
  await new Promise<void>((done) => view.requestAnimationFrame(() => view.requestAnimationFrame(() => done())));
  if (page.printWindow) await page.printWindow();
  else view.print();
}
