<script lang="ts">
  import Modal from './Modal.svelte';
  import { G } from '../game.svelte';
  import { setNotation } from '../format';
  import { music } from '../../audio/audio';
  import type { Notation } from '../../engine/state';
  import { applySettingsDom } from '../ui';
  import { playtest } from '../playtest.svelte';
  import { SANDBOX } from '../game.svelte';
  let forgetMsg = $state('');
  let { open, onclose }: { open: boolean; onclose: () => void } = $props();
  const V = $derived(G.view);
  let exported = $state('');
  let importText = $state('');
  let importMsg = $state('');
  let confirmReset = $state(false);

  function set<K extends keyof typeof V.s.settings>(k: K, v: (typeof V.s.settings)[K]) {
    G.act((st) => (st.settings[k] = v));
    playtest.ui('setting', { key: k, value: v });
    if (k === 'notation') setNotation(v as Notation);
    if (k === 'volume' || k === 'muted') {
      if (!G.s.settings.muted) music.enable();
      music.set(G.s.settings.volume, G.s.settings.muted);
    }
    applyDom();
  }
  const applyDom = () => applySettingsDom(G.s);
  async function doExport() {
    exported = G.exportSave();
    playtest.ui('export');
    try {
      await navigator.clipboard.writeText(exported);
      importMsg = 'Copied to the clipboard.';
    } catch {
      importMsg = 'Select the text below and copy it.';
    }
  }
  function doImport() {
    try {
      G.importSave(importText.trim());
      playtest.ui('import');
      importMsg = 'Save loaded.';
      importText = '';
      applyDom();
    } catch (e) {
      importMsg = `That save could not be read, so nothing was changed. (${(e as Error).message})`;
    }
  }
</script>

<Modal {open} {onclose} title="Settings">
  <div class="grid">
    <label for="set-notation">Numbers</label>
    <!-- svelte-ignore a11y_autofocus -->
    <select id="set-notation" autofocus value={V.s.settings.notation} onchange={(e) => set('notation', (e.target as HTMLSelectElement).value as Notation)}>
      <option value="scientific">Scientific (1.50e9)</option>
      <option value="engineering">Engineering (15.0e9)</option>
      <option value="named">Named (1.50 billion)</option>
    </select>

    <span>Sound</span>
    <div class="row">
      <label class="row"><input type="checkbox" checked={!V.s.settings.muted} onchange={() => set('muted', !V.s.settings.muted)} /> On</label>
      <input type="range" min="0" max="1" step="0.05" value={V.s.settings.volume} aria-label="Volume" oninput={(e) => set('volume', Number((e.target as HTMLInputElement).value))} />
    </div>

    <label for="set-motion">Motion</label>
    <select id="set-motion" value={V.s.settings.reducedMotion} onchange={(e) => set('reducedMotion', (e.target as HTMLSelectElement).value as 'system' | 'on' | 'off')}>
      <option value="system">Follow my system</option>
      <option value="on">Reduce motion</option>
      <option value="off">Full motion</option>
    </select>

    <label for="set-scale">Text size</label>
    <select id="set-scale" value={String(V.s.settings.textScale)} onchange={(e) => set('textScale', Number((e.target as HTMLSelectElement).value))}>
      {#each [1, 1.125, 1.25, 1.375, 1.5] as v}<option value={String(v)}>{Math.round(v * 100)}%</option>{/each}
    </select>

    <span>Away</span>
    <label class="row"><input type="checkbox" checked={V.s.settings.offline} onchange={() => set('offline', !V.s.settings.offline)} /> Keep running while I am away</label>

    {#if V.s.nodes['a.comet']}
      <span>Comets</span>
      <label class="row"><input type="checkbox" checked={V.s.auto.cometCatch} onchange={() => G.do({ c: 'auto', key: 'cometCatch', value: !V.s.auto.cometCatch })} /> Let the Comet-catcher re-engage for comets</label>
    {/if}
    {#if V.s.nodes['a.dawn']}
      <span>Auto-Dawn</span>
      <div>
        <label class="row"><input type="checkbox" checked={V.s.auto.dawn} onchange={() => G.do({ c: 'auto', key: 'dawn', value: !V.s.auto.dawn })} /> Take the Dawn on its own</label>
        <label class="row small">when it pays at least <input type="number" min="1" style="width:6rem" value={V.s.auto.dawnMinStarlight} onchange={(e) => G.do({ c: 'auto', key: 'dawnMinStarlight', value: Math.max(1, Number((e.target as HTMLInputElement).value) || 1) })} /> Starlight</label>
      </div>
    {/if}
  </div>

  {#if !SANDBOX}
    <hr class="rule" />
    <h3>Playtest</h3>
    <p class="small dim">While this is on, how you play (what you buy, how you tune, and copies of your save) is sent to the game’s maker to help tune it.</p>
    <label class="row"><input type="checkbox" checked={playtest.enabled} onchange={() => playtest.setEnabled(!playtest.enabled)} /> Send my play to the maker</label>
    <label class="row small">Your name for the maker (optional) <input type="text" maxlength="40" style="width:10rem" value={playtest.name} onchange={(e) => playtest.setName((e.target as HTMLInputElement).value)} /></label>
    <div class="row wrap">
      <button onclick={async () => { forgetMsg = (await playtest.forget()) ? 'Everything sent so far was deleted, and sending is off.' : 'It could not be deleted right now. Sending is off; try again later.'; }}>Delete what was sent</button>
    </div>
    {#if forgetMsg}<p class="small" role="status">{forgetMsg}</p>{/if}
  {/if}

  <hr class="rule" />
  <h3>Your save</h3>
  <p class="small dim">Saved in this browser every 15 seconds. Export a copy to move it or keep it safe.</p>
  <div class="row wrap">
    <button onclick={doExport}>Export save</button>
  </div>
  {#if exported}<textarea readonly rows="3" aria-label="Exported save" onfocus={(e) => (e.target as HTMLTextAreaElement).select()}>{exported}</textarea>{/if}
  <label class="small" for="imp">Paste a save to import it</label>
  <textarea id="imp" rows="3" bind:value={importText}></textarea>
  <div class="row wrap"><button disabled={!importText.trim()} onclick={doImport}>Import save</button></div>
  {#if importMsg}<p class="small" role="status">{importMsg}</p>{/if}

  <hr class="rule" />
  {#if !confirmReset}
    <button class="danger" onclick={() => (confirmReset = true)}>Start over…</button>
  {:else}
    <p class="small warn">This erases the orrery, every star, and every page. Export first if you might want it back.</p>
    <div class="row wrap">
      <button class="danger" onclick={() => { playtest.ui('hard reset'); G.hardReset(); confirmReset = false; applyDom(); onclose(); }}>Erase and start over</button>
      <button onclick={() => (confirmReset = false)}>Keep my game</button>
    </div>
  {/if}
  <form method="dialog" class="actions"><button>Close</button></form>
</Modal>

<style>
  .grid { display: grid; grid-template-columns: max-content 1fr; gap: 0.6rem 1rem; align-items: center; margin-top: 0.8rem; }
  textarea { width: 100%; margin: 0.4rem 0; font-size: 0.8rem; }
  .wrap { flex-wrap: wrap; }
  .danger { border-color: var(--warn); color: var(--warn); }
  @media (max-width: 480px) { .grid { grid-template-columns: 1fr; } }
</style>
