<script lang="ts">
  import { onMount } from 'svelte';
  import { G } from '../game.svelte';
  import { EphemerisRenderer } from '../../render/ephemeris';
  import { compileHall } from '../../engine/live';
  import { draftChanged } from '../../engine/actions';
  import { live } from '../../engine/live';
  import { tempo } from '../../engine/derived';
  import { fmtTime } from '../format';

  let canvas: HTMLCanvasElement;
  const V = $derived(G.view);
  const fog = $derived(V.s.vigil === 'fog');
  const line = $derived.by(() => {
    const hl = live(V.s).halls.find((h) => h.hall === G.hall);
    const t = tempo(V.s);
    if (!hl || hl.c.n < 2 || hl.c.fullL === Infinity || !(t > 0)) return '';
    return `Grand Conjunction every ${hl.c.fullL} beats. Next in ${fmtTime((hl.c.fullL - (V.s.beat % hl.c.fullL)) / t)}.`;
  });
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
  <p class="line small">{line}</p>
  {#if fog}<p class="fog dim">Fog: the Ephemeris is dark tonight. Tune by ear and eye.</p>{/if}
</section>

<style>
  .eph { height: 7.5rem; position: relative; }
  canvas { width: 100%; height: 100%; display: block; }
  .hidden { visibility: hidden; }
  .fog { position: absolute; inset: 0; display: grid; place-items: center; font-family: var(--display); margin: 0; }
  .line { display: none; margin: 0; padding: 0.45rem 1rem; }
  @media (max-width: 760px) {
    .eph { height: auto; }
    canvas { display: none; }
    .line { display: block; }
  }
</style>
