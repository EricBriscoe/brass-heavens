<script lang="ts">
  import { tick } from 'svelte';
  import { G } from '../game.svelte';
  let { hidden = false }: { hidden?: boolean } = $props();
  let region: HTMLDivElement;
  let returnTo: HTMLElement | null = null;
  $effect(() => {
    G.toastsSuppressed = hidden;
  });

  async function dismiss(id: number) {
    const i = G.toasts.findIndex((t) => t.id === id);
    G.toasts = G.toasts.filter((t) => t.id !== id);
    await tick();
    const buttons = region.querySelectorAll<HTMLButtonElement>('button');
    const next = buttons[Math.min(i, buttons.length - 1)];
    if (next) next.focus();
    else {
      G.toastsHeld = false;
      (returnTo ?? document.body).focus?.();
    }
  }
</script>

<div class="toasts" role="region" aria-label="Notifications" {hidden} bind:this={region}
  onfocusin={(e) => {
    if (!G.toastsHeld && e.relatedTarget instanceof HTMLElement && !region.contains(e.relatedTarget)) returnTo = e.relatedTarget;
    G.toastsHeld = true;
  }}
  onfocusout={(e) => {
    if (!(e.relatedTarget instanceof Node && region.contains(e.relatedTarget))) G.toastsHeld = false;
  }}>
  {#each G.toasts as t (t.id)}
    <div class="toast {t.kind}">
      <span>{t.text}</span>
      <button aria-label="Dismiss notification" onclick={() => dismiss(t.id)}>×</button>
    </div>
  {/each}
</div>
