<script lang="ts">
  import { onMount } from 'svelte';
  import { G } from '../game.svelte';
  import { EphemerisRenderer } from '../../render/ephemeris';
  import { compileHall } from '../../engine/live';
  import { draftChanged } from '../../engine/actions';

  let canvas: HTMLCanvasElement;
  const V = $derived(G.view);
  const fog = $derived(V.s.vigil === 'fog');
  onMount(() => {
    const r = new EphemerisRenderer(canvas);
    let raf = 0;
    let draftL: number | null = null;
    let lastDraft = 0;
    const loop = (now: number) => {
      if (now - lastDraft > 250) {
        lastDraft = now;
        draftL = draftChanged(G.s) ? (compileHall(G.s, G.hall, true)?.c.fullL ?? null) : null;
        if (draftL === Infinity) draftL = null;
      }
      if (G.s.vigil !== 'fog') r.draw(G.s, G.hall, draftL);
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  });
</script>

<section class="eph" aria-label="Ephemeris: upcoming chimes">
  <canvas bind:this={canvas} aria-hidden="true" class:hidden={fog}></canvas>
  {#if fog}<p class="fog dim">Fog: the Ephemeris is dark tonight. Tune by ear and eye.</p>{/if}
</section>

<style>
  .eph { height: 7.5rem; position: relative; }
  canvas { width: 100%; height: 100%; display: block; }
  .hidden { visibility: hidden; }
  .fog { position: absolute; inset: 0; display: grid; place-items: center; font-family: var(--display); margin: 0; }
  @media (max-width: 760px) { .eph { height: 6rem; } }
</style>
