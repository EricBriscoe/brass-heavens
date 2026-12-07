<script lang="ts">
  import { api, parse, type PlayerDetail } from './api';
  import { buildTimeline, posOf, type EventRow } from './replay';
  import { describe } from './describe';
  import { importString } from '../engine/save';
  import { fmtTime } from '../app/format';
  import { MILESTONES } from '../app/milestones';
  import LineChart from './LineChart.svelte';
  import Replay from './Replay.svelte';
  import { openSandbox } from './sandbox';

  let { id, onBack, onDeleted }: { id: string; onBack: () => void; onDeleted: () => void } = $props();

  let data = $state<PlayerDetail | null>(null);
  let error = $state('');
  $effect(() => {
    data = null;
    api<PlayerDetail>(`player/${encodeURIComponent(id)}`).then((d) => (data = d), (e) => (error = (e as Error).message));
  });

  const saves = new Map<string, string>();
  async function saveOf(snapId: string): Promise<string> {
    let s = saves.get(snapId);
    if (!s) {
      s = (await api<{ save: string }>(`snapshot/${encodeURIComponent(snapId)}`)).save;
      saves.set(snapId, s);
    }
    return s;
  }
  const load = async (snapId: string) => importString(await saveOf(snapId));

  // Metrics extend the last stretch of the replay to the last thing the player did.
  const allEvents = $derived<EventRow[]>(
    data ? [...data.events, ...data.metrics.map((m, i) => ({ id: `m${i}`, session_id: '', kind: 'metric', at: m.at, gt: m.gt, data: null }))] : [],
  );
  const tl = $derived(data ? buildTimeline(data.snapshots, allEvents) : null);
  const metrics = $derived((data?.metrics ?? []).map((m) => ({ at: m.at, d: parse<Record<string, number>>(m.data) ?? {} })));
  const lumen = $derived(metrics.filter((m) => Number.isFinite(m.d.lumen)).map((m) => ({ x: (m.d.play ?? 0) / 60, y: m.d.lumen })));
  const rate = $derived(metrics.filter((m) => Number.isFinite(m.d.rate)).map((m) => ({ x: (m.d.play ?? 0) / 60, y: m.d.rate })));
  const marks = $derived(
    (data?.events ?? [])
      .filter((e) => e.kind === 'milestone')
      .map((e) => parse<{ id: string; play: number; late?: boolean }>(e.data))
      .filter((d): d is { id: string; play: number } => !!d && !('late' in d && d.late))
      .map((d) => ({ x: d.play / 60, label: MILESTONES.find((m) => m.id === d.id)?.label ?? d.id })),
  );
  const lastMetric = $derived(metrics[metrics.length - 1]?.d ?? null);
  const device = $derived(parse<Record<string, unknown>>(data?.player.device));
  const fmtMin = (m: number) => fmtTime(m * 60);
  const fmtLogY = (y: number) => `10^${Math.round(y * 10) / 10}`;

  const KINDS = ['act', 'milestone', 'ev', 'ui', 'flag', 'err', 'session'] as const;
  let shown = $state<Record<string, boolean>>({ act: true, milestone: true, ev: false, ui: false, flag: true, err: true, session: true });
  let limit = $state(300);
  const log = $derived((data?.events ?? []).filter((e) => shown[e.kind]).slice().reverse());

  let replay = $state<{ jump: (p: number) => void } | null>(null);
  let confirmDel: HTMLDialogElement;
  async function del() {
    await api(`player/${encodeURIComponent(id)}`, { method: 'DELETE' });
    onDeleted();
  }
</script>

<div class="stack">
  <div class="row"><button class="link" onclick={onBack}>← All players</button></div>
  {#if error}<p class="warn" role="alert">{error}</p>{/if}
  {#if !data}
    {#if !error}<p class="dim">Loading…</p>{/if}
  {:else}
    <header class="spread wrap">
      <div>
        <h2>{data.player.name ?? 'Unnamed player'}</h2>
        <p class="small dim">{id} · {data.sessions.length} sessions · first {new Date(data.player.first_seen).toLocaleString()} · last {new Date(data.player.last_seen).toLocaleString()}</p>
        <p class="small dim">{device ? `${device.browser ?? ''} ${device.mobile ? 'phone/tablet' : 'desktop'} ${device.w}×${device.h}` : ''}{data.player.build ? ` · build ${data.player.build}` : ''}</p>
      </div>
      <div class="small stack right">
        {#if lastMetric}<div>{fmtTime(lastMetric.play ?? 0)} played · Night {lastMetric.night} · Age {lastMetric.age} · Codex {lastMetric.codex}</div>{/if}
        <button class="danger" onclick={() => confirmDel.showModal()}>Delete this player’s data</button>
      </div>
    </header>

    {#if tl}<Replay bind:this={replay} {tl} {load} />{/if}

    <section aria-labelledby="growth">
      <h3 id="growth">Growth</h3>
      <div class="charts">
        <LineChart title="Lumen held (log₁₀)" points={lumen} {marks} fmtY={fmtLogY} fmtX={fmtMin} />
        <LineChart title="Income per second (log₁₀)" points={rate} {marks} fmtY={fmtLogY} fmtX={fmtMin} />
      </div>
    </section>

    <section aria-labelledby="snaps">
      <h3 id="snaps">Snapshots</h3>
      <div class="scroll"><table>
        <thead><tr><th scope="col">When</th><th scope="col">Why</th><th scope="col">Night · Age</th><th scope="col">Played</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
        <tbody>
          {#each data.snapshots.slice().reverse() as sn (sn.id)}
            <tr>
              <td>{new Date(sn.at).toLocaleString()}</td><td>{sn.reason}</td><td class="num">{sn.night} · {sn.age}</td><td class="num">{fmtTime(sn.play)}</td>
              <td class="row">
                <button onclick={() => tl && replay?.jump(posOf(tl, sn.at, sn.gt))}>Replay from here</button>
                <button onclick={async () => openSandbox(await saveOf(sn.id))}>Open in sandbox</button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    </section>

    <section aria-labelledby="log">
      <h3 id="log">What they did</h3>
      <fieldset class="row wrap small"><legend class="sr-only">Show</legend>
        {#each KINDS as k}<label class="row"><input type="checkbox" bind:checked={shown[k]} /> {k}</label>{/each}
      </fieldset>
      <div class="scroll tall"><table>
        <thead><tr><th scope="col">When</th><th scope="col">Game time</th><th scope="col">What</th><th scope="col"><span class="sr-only">Replay</span></th></tr></thead>
        <tbody>
          {#each log.slice(0, limit) as e (e.id)}
            <tr class:flag={e.kind === 'flag' || e.kind === 'err'}>
              <td class="small">{new Date(e.at).toLocaleTimeString()}</td>
              <td class="num small">{fmtTime(e.gt)}</td>
              <td>{describe(e.kind, e.data)}</td>
              <td><button class="link" onclick={() => tl && replay?.jump(posOf(tl, e.at, e.gt))}>Replay here</button></td>
            </tr>
          {/each}
        </tbody>
      </table></div>
      {#if log.length > limit}<button onclick={() => (limit += 300)}>Show 300 more ({log.length - limit} left)</button>{/if}
    </section>
  {/if}
</div>

<dialog bind:this={confirmDel} closedby="any" aria-labelledby="del-title">
  <h1 id="del-title">Delete this player’s data?</h1>
  <p>Every event, metric and snapshot recorded for this player is removed from the server. This cannot be undone.</p>
  <div class="row">
    <!-- svelte-ignore a11y_autofocus (the safe action of a destructive confirmation takes focus) -->
    <button autofocus onclick={() => confirmDel.close()}>Keep it</button>
    <button class="danger" onclick={async () => { confirmDel.close(); await del(); }}>Delete</button>
  </div>
</dialog>

<style>
  .charts { display: grid; grid-template-columns: 1fr 1fr; gap: 1rem; }
  @media (max-width: 900px) { .charts { grid-template-columns: 1fr; } }
  .scroll { max-height: 18rem; overflow: auto; }
  .scroll.tall { max-height: 34rem; }
  tr.flag td { color: var(--warn); }
  .right { text-align: right; align-items: flex-end; }
</style>
