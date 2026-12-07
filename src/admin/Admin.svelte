<script lang="ts">
  import { api, clearToken, getToken, setToken, Unauthorized, type Overview as OV } from './api';
  import Overview from './Overview.svelte';
  import Player from './Player.svelte';

  let token = $state('');
  let remember = $state(false);
  let authed = $state(!!getToken());
  let message = $state('');
  let data = $state<OV | null>(null);
  let player = $state<string | null>(new URLSearchParams(location.hash.slice(1)).get('player'));

  async function refresh() {
    try {
      data = await api<OV>('overview');
    } catch (e) {
      if (e instanceof Unauthorized) {
        clearToken();
        authed = false;
        message = 'That token was refused.';
      } else message = (e as Error).message;
    }
  }
  $effect(() => {
    if (authed) void refresh();
  });
  $effect(() => {
    history.replaceState(null, '', player ? `#player=${encodeURIComponent(player)}` : location.pathname);
  });
  function open(e: SubmitEvent) {
    e.preventDefault();
    if (!token.trim()) return;
    setToken(token.trim(), remember);
    token = '';
    message = '';
    authed = true;
  }
</script>

<header class="top spread">
  <h1>Brass Heavens · Playtest review</h1>
  {#if authed}
    <div class="row">
      <button onclick={refresh}>Refresh</button>
      <button class="link" onclick={() => { clearToken(); authed = false; data = null; }}>Sign out</button>
    </div>
  {/if}
</header>

<main>
  {#if !authed}
    <form class="gate stack" onsubmit={open}>
      <label class="stack">Admin token <input type="password" autocomplete="current-password" bind:value={token} /></label>
      <label class="row small"><input type="checkbox" bind:checked={remember} /> Remember on this device</label>
      <div><button class="primary" type="submit">Open</button></div>
      {#if message}<p class="warn" role="alert">{message}</p>{/if}
      <p class="small dim">The token is in the file <code>.playtest-admin-token</code> at the root of the game’s repository.</p>
    </form>
  {:else if player}
    <Player id={player} onBack={() => (player = null)} onDeleted={() => { player = null; void refresh(); }} />
  {:else if data}
    <Overview {data} onOpen={(id) => (player = id)} />
  {:else}
    <p class="dim">{message || 'Loading…'}</p>
  {/if}
</main>
