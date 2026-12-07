<script lang="ts">
  import { G } from '../game.svelte';
  let { hidden = false }: { hidden?: boolean } = $props();
</script>

<div class="toasts" role="region" aria-label="Notifications" hidden={hidden}>
  {#each G.toasts as t (t.id)}
    <div class="toast {t.kind}">
      <span>{t.text}</span>
      <button aria-label="Dismiss" onclick={() => (G.toasts = G.toasts.filter((x) => x.id !== t.id))}>×</button>
    </div>
  {/each}
</div>
