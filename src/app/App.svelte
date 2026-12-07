<script lang="ts">
  import { onMount } from 'svelte';
  import { G } from './game.svelte';
  import TopBar from './components/TopBar.svelte';
  import Workbench from './components/Workbench.svelte';
  import OrreryPanel from './components/OrreryPanel.svelte';
  import Ephemeris from './components/Ephemeris.svelte';
  import Works from './components/Works.svelte';
  import Codex from './components/Codex.svelte';
  import Firmament from './components/Firmament.svelte';
  import Vigils from './components/Vigils.svelte';
  import Halls from './components/Halls.svelte';
  import Journal from './components/Journal.svelte';
  import Stats from './components/Stats.svelte';
  import Settings from './components/Settings.svelte';
  import Almanac from './components/Almanac.svelte';
  import Ending from './components/Ending.svelte';
  import Toasts from './components/Toasts.svelte';
  import Modal from './components/Modal.svelte';
  import { canDawn, dawn, dawnGain } from '../engine/prestige';
  import { tempo } from '../engine/derived';
  import { RES_BY_KEY } from '../engine/resonance';
  import { PAGE_BY_ID, JOURNAL } from '../engine/content/journal';
  import { VIGIL_BY_ID } from '../engine/content/vigils';
  import { music } from '../audio/audio';
  import { fmt, fmtLog } from './format';
  import { announce, applySettingsDom } from './ui';
  import { SANDBOX } from './game.svelte';
  import { playtest } from './playtest.svelte';

  type Tab = 'bench' | 'works' | 'codex' | 'firmament' | 'vigils' | 'halls' | 'journal' | 'stats';
  const V = $derived(G.view);
  let narrow = $state(false);
  let tab = $state<Tab>('works');
  let settingsOpen = $state(false);
  let dawnOpen = $state(false);
  let endingOpen = $state(false);
  let dawning = $state(false);
  let confirmState = $state<{ text: string; ok: string; run: () => void } | null>(null);
  const intro = $derived(!V.s.works.mainspring && V.s.dawns === 0 && V.s.precessions === 0);
  const unread = $derived(JOURNAL.filter((p) => V.s.journal[p.id] !== undefined).length - V.s.journalSeen);
  const tabs = $derived.by(() => {
    const t: { id: Tab; label: string; badge?: number }[] = [];
    if (narrow && !intro) t.push({ id: 'bench', label: 'Workbench' });
    t.push({ id: 'works', label: 'Works' });
    if (!intro) t.push({ id: 'codex', label: 'Codex' });
    if (V.s.starlightTotal > 0 || V.s.dawns > 0 || V.s.precessions > 0) t.push({ id: 'firmament', label: 'Firmament' });
    if (V.s.nodes['a.vigil']) t.push({ id: 'vigils', label: 'Vigils' });
    if (V.s.nodes['a.pole'] || V.s.precessions > 0) t.push({ id: 'halls', label: 'Halls' });
    t.push({ id: 'journal', label: 'Journal', badge: tab === 'journal' ? 0 : unread });
    if (!intro) t.push({ id: 'stats', label: 'Stats' });
    return t;
  });
  const modalOpen = $derived(settingsOpen || dawnOpen || endingOpen || !!confirmState || !!G.almanac || G.otherTab || !!G.message);

  $effect(() => {
    if (!tabs.some((t) => t.id === tab)) tab = tabs[0].id;
  });
  $effect(() => {
    if (!V.s.halls[G.hall]?.owned) G.hall = 0;
  });

  function confirm(text: string, ok: string, run: () => void) {
    confirmState = { text, ok, run };
  }
  function takeDawn() {
    const g = dawnGain(G.s);
    if (G.do({ c: 'dawn' })) {
      dawning = true;
      setTimeout(() => (dawning = false), 2600);
      G.toast(`Dawn. +${fmt(g)} Starlight. A star returns to the sky.`, 'discover');
      announce(`Dawn taken. ${g} Starlight.`);
    }
    dawnOpen = false;
  }
  function soundChoice(on: boolean) {
    G.act((st) => {
      st.settings.soundPrompted = true;
      st.settings.muted = !on;
    });
    if (on) music.enable();
    playtest.ui('sound', { on });
    music.set(G.s.settings.volume, G.s.settings.muted);
  }

  onMount(() => {
    applySettingsDom(G.s);
    const mq = matchMedia('(max-width: 1100px)');
    narrow = mq.matches;
    mq.addEventListener('change', (e) => (narrow = e.matches));
    if (!G.s.settings.muted) {
      // Browsers need a gesture before audio can start.
      const start = () => {
        music.enable();
        music.set(G.s.settings.volume, G.s.settings.muted);
        removeEventListener('pointerdown', start);
        removeEventListener('keydown', start);
      };
      addEventListener('pointerdown', start);
      addEventListener('keydown', start);
    }
    G.onFrame = (b0, b1, dt) => music.frame(G.s, b0, b1, dt, tempo(G.s));
    let lastAnnounce = 0;
    let lastLevelToast = 0;
    const off = G.on((e) => {
      const now = performance.now();
      switch (e.t) {
        case 'discover': {
          const r = RES_BY_KEY.get(e.key);
          G.toast(`Discovered ${r?.name ?? e.key} (${e.key})`, 'discover');
          if (now - lastAnnounce > 10000) { lastAnnounce = now; announce(`New resonance: ${r?.name ?? e.key}`); }
          break;
        }
        case 'level':
          if (now - lastLevelToast > 4000) { lastLevelToast = now; G.toast(`${RES_BY_KEY.get(e.key)?.name ?? e.key} reached level ${e.level}`, 'level'); }
          break;
        case 'gc':
          if (now - lastAnnounce > 10000 && G.s.stats.gcs < 50) { lastAnnounce = now; announce(`Grand Conjunction: ${fmtLog(e.log)}`); }
          break;
        case 'comet':
          if (e.caught) G.toast('Comet caught: that Grand Conjunction rang five times as bright.', 'comet');
          break;
        case 'vigil':
          G.toast(`Vigil kept: ${VIGIL_BY_ID.get(e.id)?.name}. ${VIGIL_BY_ID.get(e.id)?.reward}`, 'vigil');
          break;
        case 'dawnOpen':
          G.toast('The Dawn is open. Take it when you are ready.', 'discover');
          announce('The Dawn is open.');
          break;
        case 'journal': {
          const p = PAGE_BY_ID.get(e.id);
          if (p) G.toast(`Journal ${p.n}. ${p.text}`, 'journal');
          break;
        }
        case 'ended':
          endingOpen = true;
          break;
      }
    });
    return off;
  });
</script>

<div class="app" class:intro>
  <TopBar ondawn={() => (dawnOpen = true)} onsettings={() => (settingsOpen = true)} />
  {#if !intro && !narrow}<Workbench />{/if}
  <OrreryPanel />
  <aside class="side" aria-label="Panels">
    <div class="tabs" role="tablist">
      {#each tabs as t (t.id)}
        <button role="tab" id="tab-{t.id}" aria-selected={tab === t.id} aria-controls="panel-{t.id}" onclick={() => { tab = t.id; playtest.ui('tab', { tab: t.id }); }}>
          {t.label}{#if t.badge && t.badge > 0}<span class="badge">{t.badge}</span>{/if}
        </button>
      {/each}
    </div>
    <div class="tabpanel" role="tabpanel" id="panel-{tab}" aria-labelledby="tab-{tab}" tabindex="-1">
      {#if tab === 'bench'}<Workbench inTab />
      {:else if tab === 'works'}<Works />
      {:else if tab === 'codex'}<Codex />
      {:else if tab === 'firmament'}<Firmament />
      {:else if tab === 'vigils'}<Vigils {confirm} />
      {:else if tab === 'halls'}<Halls {confirm} />
      {:else if tab === 'journal'}<Journal />
      {:else}<Stats />{/if}
    </div>
  </aside>
  {#if !intro}<Ephemeris />{:else}<div class="eph"></div>{/if}
</div>

{#if SANDBOX}
  <div class="sandbox" role="region" aria-label="Sandbox">Sandbox: a copy of a playtest save. Nothing here is saved or recorded.</div>
{/if}
<div class="prompts">
{#if !SANDBOX && !playtest.noticeSeen}
  <div class="notice" role="region" aria-label="Playtest notice">
    <p>This is a playtest. If you agree, the game sends how you play to its maker to help tune it: what you buy and tune, copies of your save, when you play, your browser type and screen size, the site that linked you here, and error reports. Nothing is sent until you choose, and you can stop or delete it in Settings.</p>
    <div class="row">
      <button class="primary" onclick={() => playtest.acknowledge(true)}>That’s fine</button>
      <button onclick={() => playtest.acknowledge(false)}>Don’t send my play</button>
    </div>
  </div>
{/if}
{#if V.s.works.mainspring && !V.s.settings.soundPrompted}
  <div class="sound" role="region" aria-label="Sound">
    <span>The orrery makes music as it turns. Turn the sound on?</span>
    <button class="primary" onclick={() => soundChoice(true)}>Turn sound on</button>
    <button onclick={() => soundChoice(false)}>Not now</button>
  </div>
{/if}
</div>

{#if dawning}<div class="dawn-wash" aria-hidden="true"></div>{/if}
<Toasts hidden={modalOpen} />
<p class="sr-only">Screen reader announcements</p>
<div id="live-region" class="sr-only" aria-live="polite"></div>

<Settings open={settingsOpen} onclose={() => (settingsOpen = false)} />
<Almanac />
<Ending open={endingOpen} onclose={() => (endingOpen = false)} />

<Modal open={dawnOpen} onclose={() => (dawnOpen = false)} title="Take the Dawn?">
  <p>The Night ends. You gain <span class="num light">{fmt(dawnGain(V.s))} Starlight</span> for tonight’s brightest chord, <span class="num">{fmtLog(V.s.brightest)}</span>, and its star returns to the sky.</p>
  <p class="small dim">Reset: Lumen, spheres, mass, escapements, depth and wheels. Kept: Starlight, the Firmament, the Codex and its Insight, the journal.</p>
  <div class="actions">
<!-- svelte-ignore a11y_autofocus -->
    <button autofocus onclick={() => (dawnOpen = false)}>Not yet</button>
    <button class="primary" disabled={!canDawn(V.s)} onclick={takeDawn}>Take the Dawn</button>
  </div>
</Modal>

<Modal open={!!confirmState} onclose={() => (confirmState = null)} title="Are you sure?">
  <p>{confirmState?.text}</p>
  <div class="actions">
<!-- svelte-ignore a11y_autofocus -->
    <button autofocus onclick={() => (confirmState = null)}>Cancel</button>
    <button class="primary" onclick={() => { confirmState?.run(); confirmState = null; }}>{confirmState?.ok}</button>
  </div>
</Modal>

<Modal open={G.otherTab} onclose={() => {}} dismissable={false} title="The orrery is running in another tab">
  <p>Only one tab can run and save the game at a time, so this one has paused.</p>
  <div class="actions">
    <!-- svelte-ignore a11y_autofocus -->
    <button class="primary" autofocus onclick={() => G.takeOver()}>Play here instead</button>
  </div>
</Modal>

<Modal open={!!G.message} onclose={() => (G.message = null)} title="A note about your save">
  <p>{G.message}</p>
  <form method="dialog" class="actions">
    <!-- svelte-ignore a11y_autofocus -->
    <button autofocus>Understood</button>
  </form>
</Modal>

<style>
  .dawn-wash { position: fixed; inset: 0; pointer-events: none; z-index: 30; background: radial-gradient(ellipse at 50% 110%, rgba(240, 160, 140, 0.55), rgba(240, 207, 106, 0.25) 45%, rgba(14, 22, 40, 0) 75%); mix-blend-mode: screen; animation: dawn 2.6s ease-in-out forwards; }
  @keyframes dawn { 0% { opacity: 0; } 35% { opacity: 1; } 100% { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .dawn-wash { display: none; } }
  :global(:root.reduce-motion) .dawn-wash { display: none; }
  .prompts { position: fixed; left: 50%; transform: translateX(-50%); top: 4.2rem; z-index: 16; display: flex; flex-direction: column; gap: 0.5rem; width: max-content; max-width: min(34rem, 92vw); }
  .notice, .sandbox { background: var(--night-2); border: 1px solid var(--brass); padding: 0.6rem 0.8rem; }
  .sandbox { position: fixed; left: 50%; transform: translateX(-50%); z-index: 16; max-width: min(34rem, 92vw); }
  .notice p { margin: 0 0 0.5rem; }
  .sandbox { border-color: var(--verdigris); color: var(--verdigris); top: auto; bottom: 8.5rem; }
  .sound { background: var(--night-2); border: 1px solid var(--brass); padding: 0.6rem 0.8rem; display: flex; gap: 0.6rem; align-items: center; flex-wrap: wrap; max-width: min(30rem, 92vw); }
</style>
