// Print / Save as PDF from the document viewer (ATM-909): the system's print dialog, whose Save as PDF makes the file,
// for the document as CompMD drew it. The viewer printed is marked `data-print-root`, and the print styles (app.css,
// `@media print`) then show it alone: no shell, panels or toolbar, its page style kept. The page is in light mode while
// the dialog is up (a dark page would print light text on white paper; CompMD's frames follow the mode too), and both
// are put back once the printing is over: when the page says so (`afterprint`), or at the page's next click or key,
// which the dialog holds back while it is up (the app's dialog may not say when it closes).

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
  // The light mode drawn (and told to CompMD's frames) before the dialog takes its picture
  await new Promise<void>((done) => view.requestAnimationFrame(() => view.requestAnimationFrame(() => done())));
  if (page.printWindow) await page.printWindow();
  else view.print();
}
