<script lang="ts">
  import { InlineNotification } from 'carbon-components-svelte';

  let {
    title = '',
    message = '',
    tone = 'neutral',
  }: {
    title?: string;
    message?: string;
    tone?: 'neutral' | 'success' | 'error';
  } = $props();

  const kind = $derived(
    tone === 'success' ? 'success' : tone === 'error' ? 'error' : 'info',
  );
</script>

<InlineNotification
  {kind}
  lowContrast
  hideCloseButton
  title={title}
  subtitle={message}
/>
