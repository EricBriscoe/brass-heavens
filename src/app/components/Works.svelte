<script lang="ts">
  import { G } from '../game.svelte';
  import { fmt } from '../format';
  import { eta, rateLog } from '../ui';
  import { buy, buyMax } from '../../engine/actions';
  import { type BuyItem, blocker, costOf, depthCap, has, massOf, tempo, primesUnlocked } from '../../engine/derived';
  import { SPHERES } from '../../engine/content/spheres';
  import { HALLS } from '../../engine/content/halls';
  import { ECON } from '../../engine/content/economy';

  const V = $derived(G.view);
  const r = $derived(rateLog(V.s));
  const firstNight = $derived(V.s.dawns === 0 && V.s.precessions === 0);

  interface Row { item: BuyItem; name: string; desc: string; max?: boolean }
  const rows = $derived.by((): Row[] => {
    void V;
    const out: Row[] = [];
    if (!V.s.works.mainspring) out.push({ item: { kind: 'mainspring' }, name: 'Mainspring', desc: 'Winds the machine: one beat a second without the crank.' });
    if (V.s.works.mainspring && (!firstNight || V.s.lumen.gte(30) || V.s.works.escapement > 0))
      out.push({ item: { kind: 'escapement' }, name: `Escapement ${V.s.works.escapement + 1}`, desc: V.s.works.escapement >= ECON.escapement.maxLevel ? 'As fast as the escapement can go.' : `Tempo ×1.2 (${tempo(V.s).toFixed(2)} → ${(tempo(V.s) * 1.2).toFixed(2)} beats a second).`, max: true });
    V.s.halls.forEach((h, hi) => {
      if (!h.owned) return;
      const next = h.spheres.findIndex((x) => !x.owned);
      if (next < 0 || !blockerVisible(hi, next)) return;
      out.push({ item: { kind: 'sphere', hall: hi, sphere: next }, name: `${SPHERES[next].name} sphere${hi ? ` (${HALLS[hi].name.replace('Hall of ', '')})` : ''}`, desc: `Mass ${fmt(SPHERES[next].mass * (HALLS[hi].massMult ?? 1))}. Joins the Workbench on a free period.` });
    });
    if (V.s.works.depth < depthCap(V.s) && (V.s.halls[0].spheres[1].owned || !firstNight))
      out.push({ item: { kind: 'depth' }, name: `Train Depth ${V.s.works.depth + 1}`, desc: 'One more gear slot on every sphere.' });
    if (!primesUnlocked(V.s).includes(3) && (V.s.works.depth >= 2 || !firstNight))
      out.push({ item: { kind: 'prime3' }, name: 'Gear cutter: 3', desc: 'Cut wheels of three. Opens the Fifth and the Twelfth.' });
    return out;
  });
  /** Spend on every sphere's mass, always buying the cheapest level next. */
  function buyAllMass() {
    G.act((st) => {
      const items = masses.map((m) => ({ kind: 'mass', hall: m.hall, sphere: m.i }) as BuyItem);
      for (let n = 0; n < 3000; n++) {
        let best: BuyItem | null = null;
        let bestCost = null;
        for (const it of items) {
          if (blocker(st, it)) continue;
          const c = costOf(st, it);
          if (!bestCost || c.lt(bestCost)) { best = it; bestCost = c; }
        }
        if (!best || !buy(st, best)) break;
      }
    });
  }
  function blockerVisible(hi: number, i: number): boolean {
    const b = blocker(V.s, { kind: 'sphere', hall: hi, sphere: i });
    return b !== 'Not yet discovered' && !(firstNight && i === 1 && !V.s.works.mainspring);
  }
  const masses = $derived.by(() => {
    void V;
    const out: { hall: number; i: number }[] = [];
    V.s.halls.forEach((h, hi) => h.spheres.forEach((x, i) => { if (h.owned && x.owned) out.push({ hall: hi, i }); }));
    return out;
  });
</script>

<div class="panel stack">
  <ul class="list">
    {#each rows as row (JSON.stringify(row.item))}
      {@const cost = costOf(V.s, row.item)}
      {@const why = blocker(V.s, row.item)}
      {@const can = !why && V.s.lumen.gte(cost)}
      <li>
        <div class="spread"><h3>{row.name}</h3><span class="num" class:light={can}>{Number.isFinite(cost.exponent) ? fmt(cost) : '—'}</span></div>
        <p class="small dim">{row.desc}</p>
        <div class="row">
          <button class:ready={can} disabled={!can} onclick={() => G.act((st) => buy(st, row.item))}>Buy</button>
          {#if row.max}<button disabled={!can} onclick={() => G.act((st) => buyMax(st, row.item))}>Buy all</button>{/if}
          <span class="tiny dim">{why ?? eta(V.s, cost, r)}</span>
        </div>
      </li>
    {/each}
  </ul>

  {#if masses.length && V.s.works.mainspring}
    <div class="spread mt"><h2>Mass</h2>{#if masses.length > 1}<button onclick={buyAllMass}>Buy all mass</button>{/if}</div>
    <p class="tiny dim">A lone sphere earns its mass every beat, on average. Mass doubles every {has(V.s, 'f.assay') ? 20 : 25} levels.</p>
    {#if has(V.s, 'a.apprentice')}
      <label class="row small"><input type="checkbox" checked={V.s.auto.mass} onchange={() => G.act((st) => (st.auto.mass = !st.auto.mass))} /> The Apprentice buys mass (only while a level costs a quarter of your Lumen or less)</label>
    {/if}
    {#if has(V.s, 'a.journeyman')}
      <label class="row small"><input type="checkbox" checked={V.s.auto.works} onchange={() => G.act((st) => (st.auto.works = !st.auto.works))} /> The Journeyman buys spheres, escapements, depth and wheels</label>
    {/if}
    <ul class="list">
      {#each masses as m (m.hall * 100 + m.i)}
        {@const item = { kind: 'mass', hall: m.hall, sphere: m.i } as BuyItem}
        {@const cost = costOf(V.s, item)}
        {@const why = blocker(V.s, item)}
        {@const can = !why && V.s.lumen.gte(cost)}
        {@const sp = V.s.halls[m.hall].spheres[m.i]}
        <li class="mass">
          <div class="spread">
            <span><span class="glyph" style:color={SPHERES[m.i].color}>{SPHERES[m.i].glyph}</span> {SPHERES[m.i].name}{m.hall ? ` (${HALLS[m.hall].name.replace('Hall of ', '')})` : ''} <span class="dim small">level {sp.massLevel}, mass {fmt(massOf(V.s, m.hall, m.i))}</span></span>
          </div>
          <div class="row">
            <button class:ready={can} disabled={!can} onclick={() => G.act((st) => buy(st, item))}>+1 level for <span class="num">{fmt(cost)}</span></button>
            <button disabled={!can} onclick={() => G.act((st) => buyMax(st, item))}>Buy all</button>
            <span class="tiny dim">{why ?? eta(V.s, cost, r)}</span>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .list { list-style: none; margin: 0; padding: 0; }
  .list li { padding: 0.5rem 0; border-bottom: 1px solid var(--rule); }
  .list li.mass { padding: 0.35rem 0; }
  .mt { margin-top: 1rem; }
  div.row { flex-wrap: wrap; }
  label.row { align-items: flex-start; }
  label.row input { margin-top: 0.3rem; }
</style>
