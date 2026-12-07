<script lang="ts">
  import { G } from '../game.svelte';
  import { fmt } from '../format';
  import { resonancesAtLimit, levelFromInsight, insightForLevel } from '../../engine/resonance';
  import { limit, strength } from '../../engine/derived';
  import { ratioPath } from '../../render/rosette';
  const V = $derived(G.view);
  const lim = $derived(limit(V.s));
  const list = $derived(resonancesAtLimit(lim));
  const found = $derived(list.filter((r) => V.s.codex[r.key]?.discovered).length);
</script>

<div class="panel">
  <p class="small dim">Every ratio two spheres can share, up to Limit {lim}. A resonance grows stronger the longer it sounds. Discovered <span class="num">{found}</span> of <span class="num">{list.length}</span>.</p>
  <ul class="grid">
    {#each list as r (r.key)}
      {@const st = V.s.codex[r.key]}
      {#if st?.discovered}
        {@const lv = levelFromInsight(st.insight)}
        {@const lo = insightForLevel(lv)}
        {@const hi = insightForLevel(lv + 1)}
        <li title="{r.name}: level {lv}, strength +{Math.round(strength(V.s, r.key, 0) * 100)}%">
          <svg viewBox="0 0 48 48" aria-hidden="true"><path d={ratioPath(r.a, r.b, 48)} /></svg>
          <div class="ratio num">{r.key}</div>
          <div class="nm">{r.name}</div>
          <div class="tiny dim">level {lv}, +{Math.round(strength(V.s, r.key, 0) * 100)}%</div>
          <div class="bar" aria-label="Insight {fmt(st.insight - lo)} of {fmt(hi - lo)} to the next level"><span style:width="{Math.min(100, ((st.insight - lo) / (hi - lo)) * 100)}%"></span></div>
        </li>
      {:else}
        <li class="unknown" aria-label="Undiscovered resonance"><span class="q">?</span></li>
      {/if}
    {/each}
  </ul>
</div>

<style>
  .grid { list-style: none; padding: 0; margin: 0.6rem 0 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(6.4rem, 1fr)); gap: 0.4rem; }
  .grid li { border: 1px solid var(--rule); padding: 0.35rem; text-align: center; min-height: 8.4rem; }
  .grid li.unknown { display: grid; place-items: center; border-style: dashed; }
  .q { font-family: var(--display); color: var(--dim); font-size: 1.4rem; }
  svg { width: 3rem; height: 3rem; stroke: var(--brass); stroke-width: 0.5; fill: none; opacity: 0.85; }
  .ratio { color: var(--light); }
  .nm { font-family: var(--display); font-size: 0.9rem; line-height: 1.15; color: var(--brass-hi); }
  .bar { height: 3px; background: var(--rule); margin-top: 0.25rem; }
  .bar span { display: block; height: 100%; background: var(--light); }
</style>
