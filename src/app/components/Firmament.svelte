<script lang="ts">
  import { G } from '../game.svelte';
  import { fmt } from '../format';
  import { CONSTELLATIONS, NODES, POLE_MIN_NODES } from '../../engine/content/firmament';
  import { buyNode, nodeBlocker, nodeCost } from '../../engine/prestige';
  const V = $derived(G.view);
  const lit = $derived(Object.keys(V.s.nodes).length);
  let sel = $state<string | null>(null);
  const node = $derived(sel ? NODES.find((n) => n.id === sel) : null);
</script>

<div class="panel">
  <p class="small dim">Stars bought with Starlight. They stay lit through every Dawn. <span class="num">{lit}</span> lit; you hold <span class="num light">{fmt(V.s.starlight)} ★</span>.</p>
  {#each CONSTELLATIONS as c (c.id)}
    {@const nodes = NODES.filter((n) => n.c === c.id)}
    <section class="con">
      <div class="spread"><h3>{c.name}</h3><span class="tiny dim">{c.blurb}</span></div>
      <svg viewBox="0 0 100 42" role="group" aria-label={c.name}>
        {#each nodes as n (n.id)}
          {#if n.requires}
            {@const r = NODES.find((m) => m.id === n.requires)}
            {#if r}<line x1={r.x * 92 + 4} y1={r.y * 34 + 4} x2={n.x * 92 + 4} y2={n.y * 34 + 4} class:on={!!V.s.nodes[n.id]} />{/if}
          {/if}
        {/each}
        {#each nodes as n (n.id)}
          {@const why = nodeBlocker(V.s, n.id)}
          <g class="star" class:lit={!!V.s.nodes[n.id]} class:ready={!V.s.nodes[n.id] && !why} class:sel={sel === n.id}
            role="button" tabindex="0" aria-label="{n.name}: {V.s.nodes[n.id] ? 'lit' : `${nodeCost(V.s, n.id)} Starlight`}"
            onclick={() => (sel = n.id)} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); sel = n.id; } }}>
            <title>{n.name}</title>
            <circle cx={n.x * 92 + 4} cy={n.y * 34 + 4} r="2.6" />
          </g>
        {/each}
      </svg>
    </section>
  {/each}
  {#if node}
    {@const why = nodeBlocker(V.s, node.id)}
    <div class="detail" aria-live="polite">
      <div class="spread"><h3>{node.name}</h3><span class="num">{V.s.nodes[node.id] ? 'lit' : `${nodeCost(V.s, node.id)} ★`}</span></div>
      <p class="small">{node.desc}</p>
      {#if node.id === 'a.pole'}<p class="tiny dim">Needs {POLE_MIN_NODES} other stars lit ({Math.max(0, lit - (V.s.nodes['a.pole'] ? 1 : 0))} now).</p>{/if}
      {#if !V.s.nodes[node.id]}
        <div class="row">
          <button class:ready={!why} disabled={!!why} onclick={() => G.act((st) => buyNode(st, node.id))}>Light this star</button>
          {#if why}<span class="tiny dim">{why}</span>{/if}
        </div>
      {/if}
    </div>
  {:else}
    <p class="small dim">Choose a star to read it.</p>
  {/if}
</div>

<style>
  .con { margin-top: 0.7rem; }
  svg { width: 100%; height: auto; display: block; margin-top: 0.2rem; overflow: visible; }
  line { stroke: var(--rule); stroke-width: 0.4; }
  line.on { stroke: var(--brass); }
  .star { cursor: pointer; outline: none; }
  .star circle { fill: var(--night); stroke: var(--dim); stroke-width: 0.5; }
  .star.ready circle { stroke: var(--verdigris); stroke-width: 0.8; }
  .star.lit circle { fill: var(--light); stroke: var(--brass-hi); }
  .star.sel circle, .star:focus-visible circle { stroke: var(--light); stroke-width: 1.1; }
  .detail { border-top: 1px solid var(--rule); margin-top: 0.8rem; padding-top: 0.6rem; position: sticky; bottom: 0; background: var(--night); }
</style>
