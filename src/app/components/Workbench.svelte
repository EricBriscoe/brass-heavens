<script lang="ts">
  import { G } from '../game.svelte';
  import { fmtLog, fmtTime } from '../format';
  import { compileHall, live } from '../../engine/live';
  import { avgPerBeat } from '../../engine/tuning';
  import { draftChanged, validateDraft, vigilBroken } from '../../engine/actions';
  import { has, period, periodsList, primesFor, tempo, mountsAllowed } from '../../engine/derived';
  import { suggestOneChange } from '../../engine/harmonist';
  import { RES_BY_KEY } from '../../engine/resonance';
  import { SPHERES } from '../../engine/content/spheres';
  import { HALLS } from '../../engine/content/halls';
  import { ECON } from '../../engine/content/economy';
  import { announce } from '../ui';
  import { playtest } from '../playtest.svelte';

  let { inTab = false }: { inTab?: boolean } = $props();
  const V = $derived(G.view);
  const h = $derived(G.hall);
  // The engine mutates its state in place and G.view only swaps its wrapper, so rows are copied each
  // tick: Svelte compares list items by identity and would skip a sphere object that changed inside.
  const rows = $derived(
    V.s.halls[h].spheres.map((sp, i) => ({ i, owned: sp.owned, mounted: sp.mounted, draftMounted: sp.draftMounted, gears: [...sp.gears], draftGears: [...sp.draftGears] })),
  );
  const fog = $derived(V.s.vigil === 'fog');
  const t = $derived(tempo(V.s));
  const draft = $derived(compileHall(V.s, h, true));
  const cur = $derived(live(V.s).halls.find((x) => x.hall === h));
  const reasons = $derived(validateDraft(V.s));
  const broken = $derived(vigilBroken(V.s));
  const changed = $derived(draftChanged(V.s));
  const primes = $derived(primesFor(V.s, h));
  const periods = $derived(periodsList(V.s, h));
  const harmLevel = $derived(has(V.s, 'a.harm3') ? 3 : has(V.s, 'a.harm2') ? 2 : has(V.s, 'a.harm1') ? 1 : 0);
  const mounted = $derived(rows.filter((x) => x.owned && x.draftMounted).length);
  const forfeit = $derived(cur && cur.c.fullL !== Infinity && V.s.beat > 0 ? (V.s.beat % cur.c.fullL) / cur.c.fullL : 0);
  let suggestion = $state<string | null>(null);
  let goal = $state<'income' | 'bright'>('income');
  let maxCycleMin = $state(10);

  function cycle(i: number, slot: number, dir: 1 | -1) {
    const opts = [1, ...primes];
    const g = V.s.halls[h].spheres[i].draftGears[slot];
    const k = opts.indexOf(g);
    G.do({ c: 'setGear', h, i, slot, p: opts[(k + dir + opts.length) % opts.length] });
    suggestion = null;
  }
  function suggest() {
    playtest.ui('suggest');
    const r = suggestOneChange(G.s, h);
    if (!r) {
      suggestion = 'No single change improves this draft.';
      return;
    }
    G.do({ c: 'setDraftPeriod', h, i: r.sphere, p: r.period });
    suggestion = `Moved ${SPHERES[r.sphere].name} to period ${r.period}: about ×${r.gain.toFixed(2)} income.`;
    announce(suggestion);
  }
  function doEngage() {
    if (G.do({ c: 'engage' })) announce('Engaged. A new Epoch begins.');
  }
  function ratio(): string {
    if (!draft || fog) return '';
    const d = avgPerBeat(draft.c);
    const c = cur ? avgPerBeat(cur.c) : -Infinity;
    if (c === -Infinity) return '';
    const r = 10 ** (d - c);
    return r >= 0.995 && r <= 1.005 ? 'same as now' : `×${r < 10 ? r.toFixed(2) : fmtLog(d - c)} of now`;
  }
</script>

<aside class={inTab ? "panel" : "bench panel"} aria-labelledby="wb-title">
  <div class="spread"><h2 id="wb-title">Workbench</h2><span class="tiny dim">{HALLS[h].name}</span></div>
  <p class="tiny dim">Each slot holds a gear. A sphere's period is the product of its gears. Changes wait here until you engage them.</p>

  <ul class="spheres">
    {#each rows as sp (sp.i)}
      {@const i = sp.i}
      {#if sp.owned}
        <li class:off={!sp.draftMounted}>
          <div class="spread">
            <label class="row name">
              <input type="checkbox" checked={sp.draftMounted} onchange={() => G.do({ c: 'toggleMount', h, i })}
                disabled={!sp.draftMounted && mounted >= mountsAllowed(V.s, h)} />
              <span class="glyph" style:color={SPHERES[i].color}>{SPHERES[i].glyph}</span>
              <span>{SPHERES[i].name}</span>
            </label>
            <select aria-label="{SPHERES[i].name} period" value={period(sp.draftGears)}
              onchange={(e) => G.do({ c: 'setDraftPeriod', h, i, p: Number((e.target as HTMLSelectElement).value) })}>
              {#if !periods.includes(period(sp.draftGears))}<option value={period(sp.draftGears)}>{period(sp.draftGears)} (gear not cut)</option>{/if}
              {#each periods as p}<option value={p}>{p}</option>{/each}
            </select>
          </div>
          <div class="gears" role="group" aria-label="{SPHERES[i].name} gears">
            {#each sp.draftGears as g, slot}
              <button class="gear" class:empty={g === 1} onclick={() => cycle(i, slot, 1)}
                oncontextmenu={(e) => { e.preventDefault(); cycle(i, slot, -1); }}
                aria-label="Gear slot {slot + 1}: {g === 1 ? 'empty' : `${g}-gear`}. Activate to change.">{g === 1 ? '·' : g}</button>
            {/each}
            <span class="period dim small">= <span class="num">{period(sp.draftGears)}</span>{sp.mounted && period(sp.gears) !== period(sp.draftGears) ? ` (now ${period(sp.gears)})` : ''}</span>
          </div>
        </li>
      {/if}
    {/each}
  </ul>

  {#if !fog && draft}
    <hr class="rule" />
    <div class="summary small stack">
      <div class="spread"><span class="dim">Income</span><span class="num">{ratio()}</span></div>
      {#if draft.c.n > 1}
      <div class="spread"><span class="dim">Grand Conjunction every</span><span class="num">{draft.c.fullL === Infinity ? 'never' : `${draft.c.fullL} beats${t > 0 ? `, ${fmtTime(draft.c.fullL / t)}` : ''}`}</span></div>
      <div class="spread"><span class="dim">Its chord</span><span class="num">{fmtLog(draft.c.logFull)}</span></div>
      {/if}
      <div>
        <span class="dim">Resonances ({draft.c.fullResCount})</span>
        <ul class="chips">
          {#each draft.c.fullResKeys as k}
            <li class:new={!V.s.codex[k]?.discovered} title={V.s.codex[k]?.discovered ? '' : 'Not yet heard'}>{V.s.codex[k]?.discovered ? RES_BY_KEY.get(k)?.name : `${k} (new)`}</li>
          {/each}
          {#if !draft.c.fullResCount}<li class="dim">none</li>{/if}
        </ul>
      </div>
    </div>
  {/if}

  {#if broken}<p class="small warn">The running tuning breaks the Vigil’s rule, so its chords do not count toward the goal. Engage one that keeps it.</p>{/if}
  {#if reasons.length && (changed || V.s.vigil === 'still')}
    <ul class="reasons small warn">{#each reasons as r}<li>{r}</li>{/each}</ul>
  {/if}

  <div class="buttons">
    <button class="primary" class:ready={changed && !reasons.length} onclick={doEngage} disabled={reasons.length > 0}
      title={changed ? 'Start the drafted tuning now' : 'Start the same tuning again from beat 0, to time a Grand Conjunction'}>{changed ? 'Engage' : 'Restart the cycle'}</button>
    <button onclick={() => G.do({ c: 'queueEngage', on: !V.s.queuedEngage })} disabled={!changed || reasons.length > 0} aria-pressed={V.s.queuedEngage}>
      {V.s.queuedEngage ? 'Waiting for the Grand Conjunction…' : 'Engage at next Grand Conjunction'}
    </button>
    {#if changed}<button onclick={() => G.do({ c: 'resetDraft' })}>Discard draft</button>{/if}
  </div>
  {#if forfeit > 0.02 && !V.s.queuedEngage}<p class="tiny dim">{changed ? 'Engaging' : 'Restarting'} now gives up the {Math.round(forfeit * 100)}% of the cycle already turned.</p>{/if}
  {#if V.s.vigil === 'still'}<p class="tiny warn">The Still Hand: {Math.max(0, 3 - V.s.engagesThisNight)} Engages left tonight.</p>{/if}

  {#if !fog}
    <hr class="rule" />
    <div class="buttons">
      <button onclick={suggest}>Suggest one change</button>
      {#if harmLevel > 0}
        <button disabled={G.harmonistBusy} onclick={() => { playtest.ui('harmonist', { goal, maxCycleMin }); G.harmonize(ECON.harmonistBudget[harmLevel], goal, maxCycleMin * 60, false, h); }}>
          {G.harmonistBusy ? 'The Harmonist is thinking…' : 'Ask the Harmonist'}
        </button>
      {/if}
    </div>
    {#if harmLevel > 0}
      <div class="row small harm">
        <label>Aim for <select bind:value={goal}><option value="income">most income</option><option value="bright">brightest chord</option></select></label>
        <label>within <input type="number" min="1" max="600" bind:value={maxCycleMin} style="width:4rem" /> min cycles</label>
      </div>
      {#if harmLevel === 3}
        <label class="row small"><input type="checkbox" checked={V.s.auto.harmonist} onchange={() => G.do({ c: 'auto', key: 'harmonist', value: !V.s.auto.harmonist })} /> Let the Harmonist retune and engage on its own</label>
      {/if}
    {/if}
    {#if suggestion}<p class="small">{suggestion}</p>{/if}
  {/if}
</aside>

<style>
  .spheres { list-style: none; padding: 0; margin: 0.6rem 0 0; }
  .spheres li { padding: 0.4rem 0; border-bottom: 1px solid var(--rule); }
  .spheres li.off { opacity: 0.6; }
  .name { gap: 0.35rem; }
  .glyph { font-size: 1.05rem; }
  .gears { display: flex; flex-wrap: wrap; gap: 0.25rem; align-items: center; margin-top: 0.3rem; }
  .gear { width: 2rem; height: 2rem; padding: 0; border-radius: 50%; font-family: var(--display); font-size: 1rem; color: var(--brass-hi); border-style: dashed; }
  .gear:not(.empty) { border-style: solid; }
  .period { margin-left: 0.3rem; }
  .chips { list-style: none; padding: 0; margin: 0.3rem 0 0; display: flex; flex-wrap: wrap; gap: 0.25rem; }
  .chips li { border: 1px solid var(--rule); padding: 0 0.35rem; font-family: var(--display); }
  .chips li.new { border-color: var(--light); color: var(--light); }
  .reasons { padding-left: 1.1rem; margin: 0.5rem 0; }
  .buttons { display: flex; flex-wrap: wrap; gap: 0.4rem; margin-top: 0.6rem; }
  .harm { flex-wrap: wrap; margin-top: 0.4rem; }
</style>
