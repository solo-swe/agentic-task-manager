<script lang="ts">
  let {
    line,
    held = false,
    left,
    top = '50%',
    onpress,
  }: {
    line: number | string;
    held?: boolean;
    left: string;
    top?: string;
    onpress: (e: MouseEvent) => void;
  } = $props();
</script>

<button
  class="diff-plus"
  class:held
  tabindex="-1"
  aria-label="Comment on line {line}"
  style:left
  style:top
  onmousedown={onpress}>+</button
>

<style>
  .diff-plus {
    pointer-events: auto;
    position: absolute;
    transform: translateY(-50%);
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--space-7);
    height: var(--space-7);
    max-height: 100%;
    padding: 0;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--accent);
    color: var(--on-accent);
    font: inherit;
    font-weight: 700;
    font-size: var(--text-sm);
    line-height: 1;
    cursor: pointer;
    user-select: none;
  }
  .diff-plus:not(.held) {
    opacity: 0.85;
  }
</style>
