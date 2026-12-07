<script lang="ts">
  import { parse, type Overview } from './api';
  import { funnel } from './funnel';
  import { fmtTime } from '../app/format';

  let { data, onOpen }: { data: Overview; onOpen: (id: string) => void } = $props();
  const rows = $derived(funnel(data.players, data.milestones));
  const ago = (t: number) => {
    const m = Math.round((Date.now() - t) / 60000);
    return m < 1 ? 'just now' : m < 60 ? `${m} min ago` : m < 48 * 60 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} days ago`;
  };
</script>

<section aria-labelledby="players-title">
  <h2 id="players-title">Players ({data.players.length})</h2>
  {#if !data.players.length}
    <p class="dim">No one has played yet. Share the game link; players appear here a few seconds after they answer the playtest notice.</p>
  {:else}
    <div class="scroll"><table>
      <thead><tr><th scope="col">Player</th><th scope="col">Last seen</th><th scope="col">Sessions</th><th scope="col">Played</th><th scope="col">Night · Age</th><th scope="col">Codex</th><th scope="col">Flags</th><th scope="col">Errors</th><th scope="col">Device</th></tr></thead>
      <tbody>
        {#each data.players as p (p.id)}
          {@const m = parse<Record<string, number>>(p.last_metric)}
          {@const d = parse<Record<string, unknown>>(p.device)}
          <tr>
            <td><button class="link" onclick={() => onOpen(p.id)}>{p.name ?? `Player ${p.id.slice(0, 6)}`}</button></td>
            <td>{ago(p.last_seen)}</td>
            <td class="num">{p.sessions}</td>
            <td class="num">{m ? fmtTime(m.play ?? 0) : '—'}</td>
            <td class="num">{m ? `${m.night} · ${m.age}` : '—'}</td>
            <td class="num">{m?.codex ?? '—'}</td>
            <td class="num" class:warn={p.flags > 0} title="Macro or script signs on the crank">{p.flags}</td>
            <td class="num" class:warn={p.errors > 0}>{p.errors}</td>
            <td class="small">{d ? `${d.browser ?? ''} ${d.mobile ? 'touch' : 'desktop'}` : ''}</td>
          </tr>
        {/each}
      </tbody>
    </table></div>
  {/if}
</section>

<section aria-labelledby="funnel-title">
  <h2 id="funnel-title">Milestones</h2>
  <p class="small dim">Share of players who reached each milestone, and the median play time it took them, beside the design’s target for a typical player.</p>
  <div class="scroll"><table class="funnel">
    <thead><tr><th scope="col">Milestone</th><th scope="col">Reached</th><th scope="col">Median play time</th><th scope="col">Target</th><th scope="col">Balance bot</th></tr></thead>
    <tbody>
      {#each rows as r (r.id)}
        <tr>
          <th scope="row">{r.label}</th>
          <td><span class="bar" style:width="{Math.round(r.share * 8)}rem" aria-hidden="true"></span> <span class="num">{r.reached} ({Math.round(r.share * 100)}%)</span></td>
          <td class="num">{r.medianMin === null ? '—' : fmtTime(r.medianMin * 60)}</td>
          <td class="dim">{r.target}</td>
          <td class="dim num">{r.botMin === null ? '—' : fmtTime(r.botMin * 60)}</td>
        </tr>
      {/each}
    </tbody>
  </table></div>
</section>

{#if data.errors.length}
  <section aria-labelledby="errors-title">
    <h2 id="errors-title">Recent errors</h2>
    <ul class="small">
      {#each data.errors as e}
        {@const d = parse<{ where?: string; msg?: string }>(e.data)}
        <li><button class="link" onclick={() => onOpen(e.player_id)}>{e.name ?? e.player_id.slice(0, 6)}</button> {new Date(e.at).toLocaleString()}: {d?.where}: {d?.msg}</li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .scroll { overflow-x: auto; }
  .bar { display: inline-block; height: 10px; background: var(--brass); border-radius: 0 4px 4px 0; vertical-align: middle; }
  .funnel th[scope='row'] { font-weight: 400; text-align: left; }
</style>
