<script lang="ts">
  // Customization as a dialog (ATM-903, docs/ui-simplification-design.md §5): Settings' Customize…, in the app's sheet
  // and the browser's ⋯ popup alike, which are too small to hold it
  import { customization } from '../customization.svelte';
  import Dialog from '../ui/Dialog.svelte';
  import CustomizationSection from './CustomizationSection.svelte';
</script>

<Dialog
  id="customize"
  title="Customization"
  open={customization.editing !== null}
  onclose={() => customization.close()}
>
  <CustomizationSection />
</Dialog>
