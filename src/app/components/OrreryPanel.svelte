<script lang="ts">
  import { onMount } from 'svelte';
  import { G } from '../game.svelte';
  import { OrreryRenderer } from '../../render/orrery';
  import { engravePlate } from '../../render/plate';
  import { reducedMotion, seconds } from '../ui';
  import { fmtLog, fmtTime } from '../format';
  import { live } from '../../engine/live';
  import { tempo, has } from '../../engine/derived';
  import { HALLS } from '../../engine/content/halls';
  import { SPHERES } from '../../engine/content/spheres';
  import { ECON } from '../../engine/content/economy';
  import { cometsOn, cometWindowSec } from '../../engine/derived';
  import { upcomingComets } from '../../engine/comets';

  let canvas: HTMLCanvasElement;
  let renderer: OrreryRenderer;
  let tip = $state<{ x: number; y: number; text: string } | null>(null);
  const V = $derived(G.view);
  const hl = $derived(live(V.s).halls.find((h) => h.hall === G.hall));
  const t = $derived(tempo(V.s));
  const toGC = $derived(hl && hl.c.fullL !== Infinity && hl.c.n > 1 ? hl.c.fullL - (V.s.beat % hl.c.fullL) : null);
  const intro = $derived(!V.s.works.mainspring && V.s.dawns === 0);
  const ownedHalls = $derived(V.s.halls.map((h, i) => (h.owned ? i : -1)).filter((i) => i >= 0));
  const comets = $derived(cometsOn(V.s) ? upcomingComets(V.s, 2) : []);
  const leadMax = $derived(Math.max(1, Math.ceil(t * ECON.crankLeadSec)));

  onMount(() => {
    renderer = new OrreryRenderer(canvas);
    const off = G.on((e) => {
      if (e.t === 'syzygy') renderer.syzygy(performance.now());
    });
    let raf = 0;
    const loop = (now: number) => {
      renderer.draw(G.s, G.hall, now, reducedMotion(G.s));
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => {
      cancelAnimationFrame(raf);
      off();
    };
  });

  function move(e: PointerEvent) {
    const r = canvas.getBoundingClientRect();
    const k = renderer?.starAt(G.s, e.clientX - r.left, e.clientY - r.top) ?? -1;
    if (k < 0) {
      tip = null;
      return;
    }
    const st = G.s.stars[k];
    tip = { x: e.clientX - r.left, y: e.clientY - r.top, text: `Night ${st.night}: a chord of ${fmtLog(st.logBright)} from periods ${st.periods.join(', ')}` };
  }

  async function engrave() {
    const blob = await engravePlate(G.s, G.hall);
    if (!blob) return;
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `brass-heavens-night-${G.s.night}.png`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  }
</script>

<section class="orrery" aria-label="The orrery">
  <canvas bind:this={canvas} aria-hidden="true" onpointermove={move} onpointerleave={() => (tip = null)}></canvas>
  {#if tip}<div class="tip small" style:left="{tip.x + 12}px" style:top="{tip.y + 12}px">{tip.text}</div>{/if}

  {#if ownedHalls.length > 1}
    <div class="halls" role="tablist" aria-label="Halls">
      {#each ownedHalls as h}
        <button role="tab" aria-selected={G.hall === h} onclick={() => (G.hall = h)}>{HALLS[h].name.replace('Hall of ', '')}</button>
      {/each}
    </div>
  {/if}

  <div class="readout">
    {#if intro}
      <p class="intro">Turn the crank.</p>
    {:else if toGC !== null}
      <p><span class="dim">Grand Conjunction in</span> <span class="num light">{t > 0 ? fmtTime(toGC / t) : `${toGC} beats`}</span></p>
    {/if}
    {#if comets.length}
      <p class="small"><span class="dim">Comets in</span> <span class="num light">{comets.map((c) => (c.start <= V.s.clock ? 'now' : fmtTime(c.start - V.s.clock))).join(' and ')}</span> <span class="dim">, each for {cometWindowSec(V.s)} s{V.s.cometHit ? '. This one is caught.' : ''}</span></p>
    {/if}
    {#if V.s.brightest > -Infinity && !intro}
      <p class="small"><span class="dim">Brightest chord tonight</span> <span class="num">{fmtLog(V.s.brightest)}</span></p>
    {/if}
    {#if V.s.vigil}<p class="small warn">Vigil: {V.s.vigil}</p>{/if}
  </div>

  <div class="controls">
    <!-- Never disabled: spam presses past the lead free-wheel, and a disabled button would drop keyboard focus mid-spam. -->
    <button class="crank" class:big={intro} class:ahead={!intro && V.s.crankLead >= leadMax}
      onclick={(e) => G.crankPress(e)}
      onkeydown={(e) => { if (e.repeat && (e.key === 'Enter' || e.key === ' ')) e.preventDefault(); }}
      title={V.s.works.mainspring ? 'Turn the machine ahead by one beat (up to 2 seconds ahead of the spring)' : 'Each turn is one beat'}>
      {intro ? 'Turn the crank' : 'Crank'}
    </button>
    {#if hl && !intro}<button onclick={engrave} title="Download this tuning as an engraved plate">Engrave plate</button>{/if}
  </div>

  <table class="sr-only">
    <caption>Spheres in the {HALLS[G.hall].name}</caption>
    <thead><tr><th>Sphere</th><th>Period</th><th>Next chime</th></tr></thead>
    <tbody>
      {#if hl}
        {#each hl.c.periods as p, i}
          <tr><td>{SPHERES[hl.idx[i]].name}</td><td>{p}</td><td>in {p - (V.s.beat % p)} beats{t > 0 ? `, ${seconds(p - (V.s.beat % p), t)}` : ''}</td></tr>
        {/each}
      {/if}
    </tbody>
  </table>
</section>

<style>
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; display: block; }
  .readout { position: absolute; left: 1rem; top: 0.8rem; pointer-events: none; }
  .readout p { margin: 0.1rem 0; }
  .intro { font-family: var(--display); font-size: 1.6rem; color: var(--brass-hi); }
  .controls { position: absolute; right: 1rem; bottom: 0.9rem; display: flex; gap: 0.5rem; }
  .crank.ahead { opacity: 0.6; }
  .crank.big { font-family: var(--display); font-size: 1.3rem; padding: 0.5rem 1.4rem; border-color: var(--brass); color: var(--light); }
  .halls { position: absolute; right: 1rem; top: 0.7rem; display: flex; gap: 0.3rem; }
  .halls button[aria-selected='true'] { border-color: var(--brass); color: var(--light); }
  .tip { position: absolute; background: var(--paper); color: var(--ink); padding: 0.3rem 0.5rem; max-width: 18rem; pointer-events: none; font-family: var(--display); }
  @media (max-width: 760px) { .intro { font-size: 1.3rem; } .halls { top: auto; bottom: 3.6rem; right: 1rem; } }
</style>
