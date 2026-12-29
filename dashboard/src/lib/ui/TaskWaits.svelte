<script lang="ts">
  import { markdownPlainText } from '../plain-text';
  import type { WaitLine } from '../waiting';

  let { wait, name }: { wait: WaitLine; name: string } = $props();
</script>

<div
  class="{name} {wait.kind}-wait"
  class:on-user={wait.onUser}
  title={wait.note ? markdownPlainText(wait.note.text ?? '') : wait.questions.map(markdownPlainText).join('\n')}
>
  {wait.text}
</div>
