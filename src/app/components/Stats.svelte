<script lang="ts">
  import { G } from '../game.svelte';
  import { fmt, fmtLog, fmtTime } from '../format';
  import { ALL_RES } from '../../engine/resonance';
  const V = $derived(G.view);
  const found = $derived(ALL_RES.filter((r) => V.s.codex[r.key]?.discovered).length);
  const rows = $derived([
    ['Time with the orrery', fmtTime(V.s.stats.playSeconds)],
    ['Beats', fmt(V.s.stats.beats)],
    ['Grand Conjunctions', fmt(V.s.stats.gcs)],
    ['Syzygies', fmt(V.s.stats.syzygies)],
    ['Comets caught', fmt(V.s.stats.comets)],
    ['Turns of the crank', fmt(V.s.stats.crankClicks)],
    ['Lumen, all time', fmt(V.s.stats.lumenTotal)],
    ['Brightest chord ever', fmtLog(V.s.brightestEver)],
    ['Resonances heard', `${found} of ${ALL_RES.length}`],
    ['Dawns', fmt(V.s.dawns)],
    ['Precessions', fmt(V.s.precessions)],
    ['Stars returned', fmt(V.s.stars.length)],
  ]);
</script>

<div class="panel">
  {#if V.s.ended}<p class="light ended">The Great Chord has sounded. The orrery runs on.</p>{/if}
  <table>
    <tbody>
      {#each rows as [k, v]}<tr><th scope="row">{k}</th><td class="num">{v}</td></tr>{/each}
    </tbody>
  </table>
</div>

<style>
  table { width: 100%; border-collapse: collapse; }
  th { text-align: left; font-weight: 400; color: var(--dim); padding: 0.3rem 0; border-bottom: 1px solid var(--rule); }
  td { text-align: right; padding: 0.3rem 0; border-bottom: 1px solid var(--rule); }
  .ended { font-family: var(--display); font-size: 1.1rem; }
</style>
