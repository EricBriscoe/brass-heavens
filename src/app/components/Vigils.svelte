<script lang="ts">
  import { G } from '../game.svelte';
  import { fmtLog } from '../format';
  import { VIGILS } from '../../engine/content/vigils';
  import { canDawn, startVigil } from '../../engine/prestige';
  let { confirm }: { confirm: (text: string, ok: string, run: () => void) => void } = $props();
  const V = $derived(G.view);
  const active = $derived(V.s.vigil ? VIGILS.find((v) => v.id === V.s.vigil) : null);
</script>

<div class="panel">
  <p class="small dim">A Vigil is one Night under one rule. Starting a Vigil takes the Dawn first. Reach the goal before your next Dawn and the reward is kept forever.</p>
  {#if active}
    <div class="active">
      <h3>Keeping the Vigil of {active.name}</h3>
      <p class="small">{active.rule}</p>
      <p class="small"><span class="dim">Goal: a chord of</span> <span class="num">{fmtLog(active.goal)}</span> <span class="dim">· best tonight within the rule</span> <span class="num">{fmtLog(V.s.vigilBest)}</span></p>
      {#if V.s.vigilsDone[active.id]}<p class="small light">Kept. The reward is yours.</p>{/if}
    </div>
  {/if}
  <ul class="list">
    {#each VIGILS as v (v.id)}
      <li>
        <div class="spread"><h3>{v.name}</h3>{#if V.s.vigilsDone[v.id]}<span class="small light">kept</span>{/if}</div>
        <p class="small">{v.rule}</p>
        <p class="tiny dim">Goal: a chord of {fmtLog(v.goal)}. Reward: {v.reward}</p>
        {#if V.s.vigil !== v.id}
          <button disabled={!canDawn(V.s)} onclick={() => confirm(`Take the Dawn now and begin the Vigil of ${v.name}? ${v.rule}`, 'Begin the Vigil', () => G.do({ c: 'startVigil', id: v.id }))}>Begin at Dawn</button>
          {#if !canDawn(V.s)}<span class="tiny dim">The Dawn is not open yet.</span>{/if}
        {/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  .active { border: 1px solid var(--brass); padding: 0.5rem 0.7rem; margin: 0.6rem 0; }
  .list { list-style: none; margin: 0; padding: 0; }
  .list li { padding: 0.55rem 0; border-bottom: 1px solid var(--rule); }
</style>
