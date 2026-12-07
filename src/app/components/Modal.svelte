<script lang="ts">
  import type { Snippet } from 'svelte';
  let { open, onclose, title, paper = false, dismissable = true, children }: {
    open: boolean;
    onclose: () => void;
    title: string;
    paper?: boolean;
    dismissable?: boolean;
    children: Snippet;
  } = $props();
  let dlg: HTMLDialogElement;
  const id = `dlg-${Math.random().toString(36).slice(2)}`;
  $effect(() => {
    if (open && !dlg.open) dlg.showModal();
    else if (!open && dlg.open) dlg.close();
  });
</script>

<dialog
  bind:this={dlg}
  class:paper
  aria-labelledby={id}
  closedby={dismissable ? 'any' : 'none'}
  oncancel={(e) => { if (!dismissable) e.preventDefault(); }}
  onclose={() => {
    if (!dismissable && open) dlg.showModal();
    else onclose();
  }}
>
  <h1 id={id}>{title}</h1>
  {@render children()}
</dialog>
