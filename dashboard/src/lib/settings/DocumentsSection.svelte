<script lang="ts">
  // Settings ▸ Documents (ATM-964, docs/settings-page-design.md §3.2): how the document viewer and a review's rendered
  // side show a document (T-404, ATM-691), and a real document in the style and size chosen. It is the viewer's own
  // page (DocumentPage, CompMD rendering it) on the viewer's desk (.doc-body), drawn by the same document styles and
  // themes (doc-styles.css, themes/*.css): nothing here styles the document. The page keeps the width the viewer
  // gives it, scaled down to fit the box
  import { DOC_SIZES, DOC_STYLES } from '../appearance';
  import DocumentPage from '../documents/DocumentPage.svelte';
  import { dashboard } from '../state.svelte';

  /** The opening of Alice's Adventures in Wonderland (public domain), with each kind of block a style draws: the title
   * and the paragraph under it (Magazine's drop cap), headings, emphasis, a quote, a list and code */
  const SAMPLE = `# Chapter I. Down the Rabbit-Hole

Alice was beginning to get very tired of sitting by her sister on the bank, and of having nothing to do: once or twice she had peeped into the book her sister was reading, but it had no pictures or conversations in it, “and what is the use of a book,” thought Alice, “without pictures or conversations?”

So she was considering in her own mind (as well as she could, for the hot day made her feel very sleepy and stupid), whether the pleasure of making a daisy-chain would be worth the trouble of getting up and picking the daisies, when suddenly a **White Rabbit with pink eyes** ran close by her.

> “Oh dear! Oh dear! I shall be late!”

There was nothing so *very* remarkable in that; nor did Alice think it so *very* much out of the way to hear the Rabbit say to itself. But when the Rabbit actually \`took a watch out of its waistcoat-pocket\`, and looked at it, and then hurried on, Alice started to her feet.

## On the way down

### What Alice saw

- Cupboards and book-shelves along the sides of the well
- Maps and pictures hung upon pegs
- A jar labeled *ORANGE MARMALADE*, but to her great disappointment it was empty

Down, down, down. Would the fall *never* come to an end? “I wonder how many miles I’ve fallen by this time?” she said aloud. “I must be getting somewhere near the center of the earth.”
`;
  const SAMPLE_LINES = SAMPLE.split('\n').length;

  const sizeIndex = $derived(
    Math.max(
      0,
      DOC_SIZES.findIndex((s) => s.id === dashboard.docSize),
    ),
  );

  let desk = $state<HTMLElement>();
  let page = $state<HTMLElement>();
  /** The page's scale: its own width (the style's, doc-styles.css) into the desk's */
  let scale = $state(1);

  $effect(() => {
    if (!desk || !page) return;
    const deskEl = desk;
    const pageEl = page;
    const fit = () => {
      const width = parseFloat(getComputedStyle(pageEl).maxWidth) || 820;
      const room = deskEl.clientWidth - 2 * parseFloat(getComputedStyle(deskEl).paddingLeft);
      scale = Math.min(1, room / width);
    };
    // Again when the style changes the page's width
    void [dashboard.docStyle, dashboard.docSize];
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(deskEl);
    return () => observer.disconnect();
  });
</script>

<section class="settings-section documents" id="settings-documents" aria-labelledby="settings-documents-title">
  <h1 class="settings-title" id="settings-documents-title">Documents</h1>
  <p class="settings-note">How the document viewer and a review’s rendered side show a document.</p>
  <div class="documents-controls">
    <div class="documents-control">
      <label class="settings-label" for="doc-style-select">Style</label>
      <select
        class="settings-select"
        id="doc-style-select"
        value={dashboard.docStyle}
        onchange={(e) => dashboard.setDocStyle(e.currentTarget.value)}
      >
        {#each DOC_STYLES as style (style.id)}<option value={style.id}>{style.name}</option>{/each}
      </select>
    </div>
    <div class="documents-control">
      <label class="settings-label" for="doc-size-slider">Text size</label>
      <!-- A slider over the sizes, smallest to largest, an A at each end in the size it gives -->
      <div class="size-slider">
        <span class="size-a small" aria-hidden="true">A</span>
        <input
          type="range"
          id="doc-size-slider"
          min="0"
          max={DOC_SIZES.length - 1}
          step="1"
          value={sizeIndex}
          aria-valuetext={DOC_SIZES[sizeIndex]?.name}
          list="doc-size-stops"
          oninput={(e) => dashboard.setDocSize(DOC_SIZES[Number(e.currentTarget.value)].id)}
        />
        <span class="size-a large" aria-hidden="true">A</span>
      </div>
      <datalist id="doc-size-stops">
        {#each DOC_SIZES as size, i (size.id)}<option value={i} label={size.name}></option>{/each}
      </datalist>
    </div>
  </div>

  <figure class="documents-preview" aria-labelledby="documents-preview-title">
    <figcaption class="settings-label" id="documents-preview-title">Preview</figcaption>
    <div
      class="documents-sample doc-sheet"
      id="documents-sample"
      data-doc-style={dashboard.docStyle === 'auto' ? null : dashboard.docStyle}
      inert
    >
      <div class="doc-body" bind:this={desk}>
        <div style:zoom={scale}>
          <DocumentPage
            text={SAMPLE}
            path="alice-in-wonderland.md"
            kind="markdown"
            lines={SAMPLE_LINES}
            zoom={scale * 100}
            bind:page
          />
        </div>
      </div>
    </div>
  </figure>
</section>

<style>
  .documents-controls {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    margin-bottom: var(--space-8);
  }
  .documents-control {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .documents-control select {
    min-width: 220px;
  }
  .size-slider {
    align-items: center;
    display: flex;
    gap: var(--space-5);
    min-height: 34px;
    min-width: 260px;
  }
  .size-slider input {
    accent-color: var(--accent);
    cursor: pointer;
    flex: 1 1 auto;
  }
  /* The ends: an A at the smallest size and at the largest (doc-styles.css --doc-scale: 0.8 and 1.3) */
  .size-a {
    color: var(--text-muted);
    font-family: Georgia, 'Times New Roman', serif;
    line-height: 1;
  }
  .size-a.small {
    font-size: calc(1rem * 0.8);
  }
  .size-a.large {
    font-size: calc(1rem * 1.3);
  }
  .documents-preview {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    margin: 0;
    padding: var(--space-6);
  }
  .documents-preview figcaption {
    margin: 0;
  }
  /* Only the window onto the top of the page is this page's: the page goes on past its foot, fading into the desk */
  .documents-sample {
    border-radius: var(--radius-md);
    max-height: 560px;
    overflow: hidden;
    position: relative;
  }
  .documents-sample .doc-body {
    overflow: hidden;
  }
  .documents-sample::after {
    background: linear-gradient(transparent, var(--doc-desk));
    bottom: 0;
    content: '';
    height: 64px;
    left: 0;
    pointer-events: none;
    position: absolute;
    right: 0;
  }
</style>
