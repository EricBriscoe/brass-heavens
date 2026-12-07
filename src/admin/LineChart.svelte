<script lang="ts">
  /** One series over play time: 2px brass line, hairline grid, crosshair + tooltip, table view. */
  interface Pt { x: number; y: number }
  interface Mark { x: number; label: string }
  let { title, points, marks = [], fmtY, fmtX }: { title: string; points: Pt[]; marks?: Mark[]; fmtY: (y: number) => string; fmtX: (x: number) => string } = $props();

  let width = $state(600);
  const H = 190, PAD = { l: 44, r: 64, t: 22, b: 26 };
  const xMax = $derived(Math.max(1e-9, ...points.map((p) => p.x), ...marks.map((m) => m.x)));
  const yLo = $derived(points.length ? Math.floor(Math.min(...points.map((p) => p.y))) : 0);
  const yHi = $derived(points.length ? Math.max(yLo + 1, Math.ceil(Math.max(...points.map((p) => p.y)))) : 1);
  const sx = (x: number) => PAD.l + (x / xMax) * (width - PAD.l - PAD.r);
  const sy = (y: number) => PAD.t + (1 - (y - yLo) / (yHi - yLo)) * (H - PAD.t - PAD.b);
  const yTicks = $derived.by(() => {
    const step = Math.max(1, Math.ceil((yHi - yLo) / 5));
    const out: number[] = [];
    for (let y = yLo; y <= yHi; y += step) out.push(y);
    return out;
  });
  // Round steps (minutes): 1, 2, 5, 10, 15, 30, 60, 120, 240, 480 …, about five ticks.
  const xTicks = $derived.by(() => {
    const steps = [0.5, 1, 2, 5, 10, 15, 30, 60, 120, 240, 480, 960, 1440, 2880];
    const step = steps.find((s) => xMax / s <= 5) ?? Math.ceil(xMax / 5);
    const out: number[] = [];
    for (let x = 0; x <= xMax + 1e-9; x += step) out.push(x);
    return out;
  });
  const path = $derived(points.map((p, i) => `${i ? 'L' : 'M'}${sx(p.x).toFixed(1)},${sy(p.y).toFixed(1)}`).join(''));
  const last = $derived(points[points.length - 1]);
  // Milestone labels only where there is room; the rest are in the tooltip.
  const labelled = $derived.by(() => {
    let lastX = -Infinity;
    return marks.map((m) => {
      const x = sx(m.x);
      const show = x - lastX > 90;
      if (show) lastX = x;
      return { ...m, px: x, show };
    });
  });

  let hover = $state<number | null>(null);
  function nearest(px: number): number {
    let best = 0;
    for (let i = 1; i < points.length; i++) if (Math.abs(sx(points[i].x) - px) < Math.abs(sx(points[best].x) - px)) best = i;
    return best;
  }
  function move(e: PointerEvent) {
    const r = (e.currentTarget as SVGElement).getBoundingClientRect();
    hover = points.length ? nearest(e.clientX - r.left) : null;
  }
  function key(e: KeyboardEvent) {
    if (!points.length) return;
    if (e.key === 'ArrowRight') hover = Math.min(points.length - 1, (hover ?? -1) + 1);
    else if (e.key === 'ArrowLeft') hover = Math.max(0, (hover ?? points.length) - 1);
    else return;
    e.preventDefault();
  }
  const hp = $derived(hover === null ? null : points[hover]);
  const near = $derived(hp ? marks.filter((m) => Math.abs(m.x - hp.x) <= xMax * 0.02) : []);
  let table = $state(false);
  const rows = $derived(points.length > 200 ? points.filter((_, i) => i % Math.ceil(points.length / 200) === 0) : points);
</script>

<figure class="chart" bind:clientWidth={width}>
  <figcaption class="spread"><span>{title}</span><button class="link" onclick={() => (table = !table)}>{table ? 'Show chart' : 'Show table'}</button></figcaption>
  {#if table}
    <div class="scroll"><table><thead><tr><th scope="col">Play time</th><th scope="col">{title}</th></tr></thead>
      <tbody>{#each rows as p}<tr><td>{fmtX(p.x)}</td><td class="num">{fmtY(p.y)}</td></tr>{/each}</tbody></table></div>
  {:else if !points.length}
    <p class="dim">No measurements yet.</p>
  {:else}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (a focusable figure read with the arrow keys) -->
    <svg {width} height={H} role="img" aria-label="{title}: from {fmtY(points[0].y)} to {fmtY(last.y)} over {fmtX(last.x)} of play. Use the arrow keys to read values."
      tabindex="0" onpointermove={move} onpointerleave={() => (hover = null)} onkeydown={key} onblur={() => (hover = null)}>
      {#each yTicks as y}
        <line class="grid" x1={PAD.l} x2={width - PAD.r} y1={sy(y)} y2={sy(y)} />
        <text class="tick" x={PAD.l - 6} y={sy(y) + 4} text-anchor="end">{fmtY(y)}</text>
      {/each}
      {#each xTicks as x}<text class="tick" x={sx(x)} y={H - 6} text-anchor="middle">{fmtX(x)}</text>{/each}
      {#each labelled as m}
        <line class="mark" x1={m.px} x2={m.px} y1={PAD.t - 4} y2={H - PAD.b} />
        {#if m.show}<text class="mlabel" x={m.px + 3} y={PAD.t - 8}>{m.label}</text>{/if}
      {/each}
      <path d={path} class="line" />
      <circle class="dot" cx={sx(last.x)} cy={sy(last.y)} r="4" />
      <text class="end" x={sx(last.x) + 8} y={sy(last.y) + 4}>{fmtY(last.y)}</text>
      {#if hp}
        <line class="cross" x1={sx(hp.x)} x2={sx(hp.x)} y1={PAD.t} y2={H - PAD.b} />
        <circle class="dot" cx={sx(hp.x)} cy={sy(hp.y)} r="4" />
      {/if}
    </svg>
    {#if hp}
      <div class="tip" style:left="{Math.min(width - 190, sx(hp.x) + 10)}px" role="status">
        <div class="dim">{fmtX(hp.x)} of play</div>
        <div><span class="key"></span>{fmtY(hp.y)}</div>
        {#each near as m}<div class="dim">{m.label}</div>{/each}
      </div>
    {/if}
  {/if}
</figure>

<style>
  .chart { position: relative; margin: 0 0 1rem; }
  figcaption { margin-bottom: 0.25rem; }
  svg { display: block; outline-offset: 2px; touch-action: none; }
  .grid { stroke: rgba(221, 212, 191, 0.12); stroke-width: 1; }
  .tick, .end, .mlabel { fill: var(--dim); font: 12px var(--ui); }
  .end { fill: var(--text); }
  .mark { stroke: rgba(221, 212, 191, 0.25); stroke-width: 1; }
  .line { fill: none; stroke: var(--brass); stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  .dot { fill: var(--brass); stroke: var(--night); stroke-width: 2; }
  .cross { stroke: var(--dim); stroke-width: 1; }
  .tip { position: absolute; top: 2.2rem; background: var(--night-3); border: 1px solid var(--rule); padding: 0.35rem 0.5rem; font-size: 0.85rem; pointer-events: none; min-width: 9rem; }
  .key { display: inline-block; width: 10px; height: 2px; background: var(--brass); vertical-align: middle; margin-right: 0.4rem; }
  .scroll { max-height: 16rem; overflow: auto; }
</style>
