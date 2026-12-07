<script lang="ts">
  import { G } from '../game.svelte';
  import { HALLS } from '../../engine/content/halls';
  import { AXIOMS } from '../../engine/content/axioms';
  import { buyAxiom, buyHall, canPrecess, greatChordCoverage, polestarGain, precess } from '../../engine/prestige';
  import { ALL_RES, RES_BY_KEY } from '../../engine/resonance';
  import { live } from '../../engine/live';
  import { tempo } from '../../engine/derived';
  import { fmtLog, fmtTime } from '../format';
  let { confirm }: { confirm: (text: string, ok: string, run: () => void) => void } = $props();
  const V = $derived(G.view);
  const cov = $derived(greatChordCoverage(V.s));
  const allOwned = $derived(V.s.halls.every((h) => h.owned));
  const L = $derived(live(V.s).allL);
  const t = $derived(tempo(V.s));
  function axiomBlock(id: string): string | null {
    if (id === 'lim16' && !V.s.axioms.lim12) return 'Needs the Duodecad first.';
    if (id === 'p13' && !V.s.axioms.p11) return 'Needs the Eleventh Wheel first.';
    return null;
  }
</script>

<div class="panel stack">
  <section>
    <h2>Precession</h2>
    <p class="small dim">Precession takes down the Firmament (the Automaton stays), and pays Polestars for the brightest chord of this Age: <span class="num">{fmtLog(V.s.brightestAge)}</span>.</p>
    <div class="row">
      <button class="primary" disabled={!canPrecess(V.s)} onclick={() => confirm(`Precess now for ${polestarGain(V.s)} Polestars? Starlight and every Firmament star outside the Automaton are reset.`, 'Precess', () => G.act((st) => precess(st)))}>
        Precess for <span class="num">{polestarGain(V.s)}</span> ✦
      </button>
      {#if !V.s.nodes['a.pole']}<span class="tiny dim">Light The Pole in the Automaton first.</span>{/if}
    </div>
  </section>

  <section>
    <h2>Halls</h2>
    <p class="small dim">Each Hall is another orrery sharing your Lumen, tempo and beat. When Halls strike together it is a Syzygy, and every pairing across them sounds.</p>
    <ul class="list">
      {#each HALLS as h, i (h.id)}
        <li>
          <div class="spread"><h3 style:color={h.tint}>{h.name}</h3>{#if V.s.halls[i].owned}<span class="small dim">built</span>{:else}<span class="num">{h.cost} ✦</span>{/if}</div>
          <p class="small">{h.rule}</p>
          {#if !V.s.halls[i].owned}<button class:ready={V.s.polestars >= h.cost} disabled={V.s.polestars < h.cost} onclick={() => G.act((st) => buyHall(st, i))}>Build</button>{/if}
        </li>
      {/each}
    </ul>
  </section>

  <section>
    <h2>Axioms</h2>
    <ul class="list">
      {#each AXIOMS as a (a.id)}
        {@const why = axiomBlock(a.id)}
        <li>
          <div class="spread"><h3>{a.name}</h3>{#if V.s.axioms[a.id]}<span class="small dim">held</span>{:else}<span class="num">{a.cost} ✦</span>{/if}</div>
          <p class="small">{a.desc}</p>
          {#if !V.s.axioms[a.id]}
            <div class="row"><button class:ready={!why && V.s.polestars >= a.cost} disabled={!!why || V.s.polestars < a.cost} onclick={() => G.act((st) => buyAxiom(st, a.id))}>Take</button>{#if why}<span class="tiny dim">{why}</span>{/if}</div>
          {/if}
        </li>
      {/each}
    </ul>
  </section>

  {#if V.s.halls.filter((h) => h.owned).length >= 2}
    <section>
      <h2>The Great Chord</h2>
      <p class="small dim">All 79 resonances, sounding in one Syzygy of all four Halls. This score counts what your drafts across every Hall would sound together: <span class="num light">{cov.covered.size}</span> of 79.</p>
      <ol class="score" aria-label="Great Chord score">
        {#each ALL_RES as r (r.key)}<li class:on={cov.covered.has(r.key)} title="{r.key} {RES_BY_KEY.get(r.key)?.name ?? ''}">{r.key}</li>{/each}
      </ol>
      {#if allOwned && L !== Infinity && t > 0}
        <p class="small"><span class="dim">All four Halls strike together every</span> <span class="num">{L} beats, {fmtTime(L / t)}</span>. <span class="dim">Next in</span> <span class="num light">{fmtTime((L - (V.s.beat % L)) / t)}</span></p>
      {/if}
    </section>
  {/if}
</div>

<style>
  .list { list-style: none; margin: 0.3rem 0 0; padding: 0; }
  .list li { padding: 0.5rem 0; border-bottom: 1px solid var(--rule); }
  .score { list-style: none; padding: 0; margin: 0.5rem 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(2.6rem, 1fr)); gap: 2px; }
  .score li { font-size: 0.68rem; text-align: center; border: 1px solid var(--rule); color: var(--dim); padding: 0.1rem 0; }
  .score li.on { background: rgba(255, 241, 194, 0.14); color: var(--light); border-color: var(--brass); }
</style>
