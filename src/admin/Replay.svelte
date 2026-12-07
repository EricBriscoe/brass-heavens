<script lang="ts">
  import { onMount } from 'svelte';
  import { Replayer, type Timeline } from './replay';
  import type { GameState } from '../engine/state';
  import { OrreryRenderer } from '../render/orrery';
  import { live } from '../engine/live';
  import { tempo } from '../engine/derived';
  import { exportString } from '../engine/save';
  import { HALLS } from '../engine/content/halls';
  import { fmt, fmtTime } from '../app/format';
  import { openSandbox } from './sandbox';

  let { tl, load }: { tl: Timeline; load: (id: string) => Promise<GameState> } = $props();

  const r = $derived(new Replayer(tl, load));
  let canvas: HTMLCanvasElement;
  let renderer: OrreryRenderer | null = null;
  let pos = $state(0);
  let playing = $state(false);
  let speed = $state(60);
  let hall = $state(0);
  let error = $state('');
  // A snapshot of what the readout shows, refreshed after each move (the replay state mutates in place).
  let view = $state<{ s: GameState; n: number } | null>(null);
  let n = 0;

  // Moves are queued so a fast scrub never runs two re-simulations at once; only the latest seek matters.
  let busy = false;
  let pendingSeek: number | null = null;
  async function pump() {
    if (busy) return;
    busy = true;
    try {
      while (pendingSeek !== null) {
        const p = pendingSeek;
        pendingSeek = null;
        await r.seek(p);
        refresh();
      }
    } catch (e) {
      error = (e as Error).message;
      playing = false;
    } finally {
      busy = false;
    }
  }
  function refresh() {
    pos = r.pos;
    if (r.state) {
      if (!r.state.halls[hall]?.owned) hall = r.state.halls.findIndex((h) => h.owned);
      view = { s: r.state, n: ++n };
    }
  }
  export function jump(p: number) {
    playing = false;
    pendingSeek = p;
    void pump();
  }

  onMount(() => {
    renderer = new OrreryRenderer(canvas);
    jump(0);
    let last = performance.now();
    let raf = 0;
    const loop = async (now: number) => {
      const dt = Math.min(0.25, (now - last) / 1000);
      last = now;
      if (playing && !busy && r.state) {
        busy = true;
        try {
          await r.step(dt * speed);
          refresh();
          if (r.pos >= tl.end) playing = false;
        } catch (e) {
          error = (e as Error).message;
          playing = false;
        } finally {
          busy = false;
        }
      }
      if (r.state && renderer) renderer.draw(r.state, Math.max(0, hall), now, matchMedia('(prefers-reduced-motion: reduce)').matches);
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  });

  const s = $derived(view?.s ?? null);
  const seg = $derived(view ? r.segment : null);
  const tuning = $derived(s ? live(s).halls.map((h) => `${HALLS[h.hall].name}: ${h.c.periods.join(', ')}`) : []);
</script>

<section class="replay" aria-labelledby="replay-title">
  <h3 id="replay-title">Replay</h3>
  <div class="cols">
    <div class="stage" role="img" aria-label="Replay of the orrery at {fmtTime(pos)} of game time">
      <canvas bind:this={canvas}></canvas>
    </div>
    <div class="side stack">
      <div class="row wrap">
        <button class="primary" onclick={() => (playing = !playing)} disabled={!tl.segments.length}>{playing ? 'Pause' : 'Play'}</button>
        <label class="row small">Speed
          <select bind:value={speed}>
            {#each [1, 10, 60, 600, 3600] as v}<option value={v}>{v}×</option>{/each}
          </select>
        </label>
        {#if s && s.halls.filter((h) => h.owned).length > 1}
          <label class="row small">Hall
            <select bind:value={hall}>{#each s.halls as h, i}{#if h.owned}<option value={i}>{HALLS[i].name}</option>{/if}{/each}</select>
          </label>
        {/if}
      </div>
      <input type="range" aria-label="Replay position" min="0" max={tl.end} step="0.1" value={pos}
        oninput={(e) => jump(Number((e.target as HTMLInputElement).value))} />
      <div class="readout small stack" data-testid="replay-readout">
        {#if s}
          <div class="spread"><span class="dim">Game time</span><span class="num">{fmtTime(pos)} of {fmtTime(tl.end)}</span></div>
          <div class="spread"><span class="dim">Lumen</span><span class="num">{fmt(s.lumen)}</span></div>
          <div class="spread"><span class="dim">Night · Age</span><span class="num">{s.night} · {s.age}</span></div>
          <div class="spread"><span class="dim">Tempo</span><span class="num">{tempo(s).toFixed(2)} beats/s</span></div>
          <div>{s.works.mainspring ? 'Mainspring wound' : 'Turned by hand'}{s.dawns ? `, ${s.dawns} Dawns` : ''}{s.precessions ? `, ${s.precessions} Precessions` : ''}</div>
          {#each tuning as t}<div class="dim">{t}</div>{/each}
          {#if seg}<div class="dim">From the snapshot “{seg.snap.reason}”, {new Date(seg.snap.at).toLocaleString()}</div>{/if}
          {#if r.lastDrift !== null}<div class="dim">Drift at the last snapshot: {Math.abs(r.lastDrift) < 1e-6 ? 'none' : `${r.lastDrift.toFixed(4)} orders of magnitude of Lumen`}</div>{/if}
          <div><button onclick={() => s && openSandbox(exportString(s))}>Open this moment in sandbox</button></div>
        {:else if !tl.segments.length}
          <p class="dim">No snapshots for this player yet.</p>
        {/if}
        {#if error}<p class="warn" role="alert">{error}</p>{/if}
      </div>
    </div>
  </div>
</section>

<style>
  .cols { display: grid; grid-template-columns: minmax(260px, 420px) 1fr; gap: 1rem; align-items: start; }
  @media (max-width: 760px) { .cols { grid-template-columns: 1fr; } }
  .stage { aspect-ratio: 1; border: 1px solid var(--rule); background: var(--night); }
  canvas { width: 100%; height: 100%; display: block; }
  input[type='range'] { width: 100%; accent-color: var(--brass); }
</style>
