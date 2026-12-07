<script lang="ts">
  import { G } from '../game.svelte';
  import { fmt, fmtLog } from '../format';
  import { rateLog } from '../ui';
  import { tempo } from '../../engine/derived';
  import { canDawn, dawnGain } from '../../engine/prestige';
  let { ondawn, onsettings }: { ondawn: () => void; onsettings: () => void } = $props();
  const V = $derived(G.view);
  const r = $derived(rateLog(V.s));
  const t = $derived(tempo(V.s));
</script>

<header class="top bar">
  <div class="lumen">
    <span class="amount num light" aria-label="Lumen">{fmt(V.s.lumen)}</span>
    <span class="unit">Lumen</span>
  </div>
  {#if V.s.works.mainspring}
    <div class="stat small"><span class="num">{fmtLog(r)}</span> <span class="dim">per second, on average</span></div>
    <div class="stat small"><span class="num">{t < 10 ? t.toFixed(2) : t.toFixed(1)}</span> <span class="dim">beats a second</span></div>
  {/if}
  <div class="grow"></div>
  {#if V.s.starlightTotal > 0}
    <div class="stat" title="Starlight: spend it on the Firmament"><span class="star">★</span> <span class="num">{fmt(V.s.starlight)}</span></div>
  {/if}
  {#if V.s.polestarsTotal > 0}
    <div class="stat" title="Polestars: spend them on Halls and Axioms"><span class="star">✦</span> <span class="num">{fmt(V.s.polestars)}</span></div>
  {/if}
  {#if V.s.dawns > 0 || V.s.flags.dawnOpen}
    <div class="stat small dim">Night {V.s.night}{V.s.precessions ? `, Age ${V.s.age}` : ''}{V.s.vigil ? ', Vigil' : ''}</div>
  {/if}
  {#if canDawn(V.s)}
    <button class="primary dawn" onclick={ondawn}>Take the Dawn <span class="num">+{fmt(dawnGain(V.s))} ★</span></button>
  {/if}
  <button class="gear" onclick={onsettings} aria-label="Settings">⚙</button>
</header>

<style>
  .bar { display: flex; align-items: baseline; gap: 1.2rem; padding: 0.5rem 1rem 0.45rem; border-bottom: 1px solid var(--rule); flex-wrap: wrap; }
  .lumen { display: flex; align-items: baseline; gap: 0.4rem; }
  .amount { font-weight: 500; font-size: 1.9rem; line-height: 1; letter-spacing: 0.01em; }
  .unit { font-family: var(--display); color: var(--brass); }
  .grow { flex: 1; }
  .star { color: var(--light); }
  .dawn { align-self: center; }
  .gear { align-self: center; border: 0; font-size: 1.2rem; padding: 0.1rem 0.4rem; }
  @media (max-width: 760px) { .bar { gap: 0.6rem 1rem; } .amount { font-size: 1.6rem; } }
</style>
