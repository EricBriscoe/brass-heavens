<script lang="ts">
  import Modal from './Modal.svelte';
  import { G } from '../game.svelte';
  import { fmt, fmtLog, fmtTime } from '../format';
  import { playtest } from '../playtest.svelte';
  const a = $derived(G.almanac);
  $effect(() => {
    if (a) playtest.ui('almanac', { away: Math.round(a.awaySec), ran: Math.round(a.seconds), capped: a.capped });
  });
</script>

<Modal open={!!a} onclose={() => G.dismissAlmanac()} title="The Almanac" paper>
  {#if a}
    <p>While you were away for {fmtTime(a.awaySec)}, the orrery ran for {fmtTime(a.seconds)}{a.capped ? ', and then the mainspring ran down' : ''}.</p>
    <table>
      <tbody>
        <tr><th scope="row">Beats</th><td class="num">{fmt(a.beats)}</td></tr>
        <tr><th scope="row">Lumen earned</th><td class="num">{fmtLog(a.lumenLog)}</td></tr>
        <tr><th scope="row">Grand Conjunctions</th><td class="num">{fmt(a.gcs)}</td></tr>
        {#if a.syzygies}<tr><th scope="row">Syzygies</th><td class="num">{fmt(a.syzygies)}</td></tr>{/if}
        {#if a.cometsCaught}<tr><th scope="row">Comets caught</th><td class="num">{fmt(a.cometsCaught)}</td></tr>{/if}
        {#if a.levels}<tr><th scope="row">Resonance levels gained</th><td class="num">{fmt(a.levels)}</td></tr>{/if}
        {#if a.discoveries.length}<tr><th scope="row">New resonances</th><td class="num">{a.discoveries.length}</td></tr>{/if}
      </tbody>
    </table>
    {#if a.capped}<p class="small">Wind a longer mainspring (the Escapement constellation, or Perpetual Motion) to keep it running longer.</p>{/if}
    <form method="dialog" class="actions">
      <!-- svelte-ignore a11y_autofocus -->
      <button class="ink" autofocus>Back to the bench</button>
    </form>
  {/if}
</Modal>

<style>
  table { width: 100%; border-collapse: collapse; margin: 0.6rem 0; }
  th { text-align: left; font-weight: 400; padding: 0.25rem 0; border-bottom: 1px solid rgba(43, 35, 24, 0.25); }
  td { text-align: right; border-bottom: 1px solid rgba(43, 35, 24, 0.25); }
  .ink { color: var(--ink); border-color: var(--ink); }
  .ink:hover { background: rgba(43, 35, 24, 0.08); }
</style>
