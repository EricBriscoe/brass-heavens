<script lang="ts">
  import { G } from '../game.svelte';
  import { JOURNAL } from '../../engine/content/journal';
  const V = $derived(G.view);
  const pages = $derived(JOURNAL.filter((p) => V.s.journal[p.id] !== undefined));
  $effect(() => {
    if (pages.length > G.s.journalSeen) G.s.journalSeen = pages.length;
  });
</script>

<div class="panel">
  <p class="small dim"><span class="num">{pages.length}</span> of {JOURNAL.length} pages found.</p>
  <ol class="pages">
    {#each [...pages].reverse() as p (p.id)}
      <li>
        <article class="page">
          <h3>{p.n}.</h3>
          <p class="text">{p.text}</p>
          <p class="hint">{p.hint}</p>
        </article>
      </li>
    {/each}
  </ol>
</div>

<style>
  .pages { list-style: none; margin: 0.6rem 0 0; padding: 0; }
  .page { background: var(--paper); color: var(--ink); padding: 0.8rem 1rem; margin-bottom: 0.6rem; border: 1px solid var(--ink); }
  .page h3 { color: var(--ink); font-size: 1rem; }
  .text { font-family: var(--display); font-size: 1.08rem; line-height: 1.5; max-width: 34em; }
  .hint { font-size: 0.86rem; color: #5a4c34; border-top: 1px solid rgba(43, 35, 24, 0.25); padding-top: 0.35rem; margin-top: 0.5rem; }
</style>
