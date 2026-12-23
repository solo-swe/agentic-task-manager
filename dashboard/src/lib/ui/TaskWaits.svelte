<script lang="ts">
  import { markdownPlainText } from '../plain-text';
  import type { WaitLine } from '../waiting';

  // Who a card's task waits on, as atm says it (ATM-717), its note or questions in full on hover (ATM-745: the Kanban
  // and Task List cards' one line). `name` is the card's own class for it
  let { wait, name }: { wait: WaitLine; name: string } = $props();
</script>

<div
  class="{name} {wait.kind}-wait"
  class:on-user={wait.onUser}
  title={wait.note ? markdownPlainText(wait.note.text ?? '') : wait.questions.map(markdownPlainText).join('\n')}
>
  {wait.text}
</div>
