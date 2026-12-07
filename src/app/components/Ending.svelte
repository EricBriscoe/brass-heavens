<script lang="ts">
  import Modal from './Modal.svelte';
  import { PAGE_BY_ID } from '../../engine/content/journal';
  let { open, onclose }: { open: boolean; onclose: () => void } = $props();
  const last = PAGE_BY_ID.get('last')!;
</script>

<Modal {open} {onclose} title="The Great Chord" paper>
  <p class="text">{last.text}</p>
  <p class="small">All seventy-nine resonances sounded at once, across four Halls. The dome is open and the sky is full.</p>
  <p class="small">Thank you for staying to listen. The orrery runs on; your statistics and an engraved plate of the final tuning are waiting.</p>
  <p class="tiny credits">Brass Heavens. Design, code and words made for this game. Typefaces: IM Fell English (Igino Marini), Alegreya Sans (Huerta Tipográfica).</p>
  <form method="dialog" class="actions">
    <!-- svelte-ignore a11y_autofocus -->
    <button class="ink" autofocus>Keep listening</button>
  </form>
</Modal>

<style>
  .text { font-family: var(--display); font-size: 1.3rem; line-height: 1.5; }
  .credits { margin-top: 1rem; opacity: 0.75; }
  .ink { color: var(--ink); border-color: var(--ink); }
</style>
