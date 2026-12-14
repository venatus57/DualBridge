<script lang="ts">
  import type { Snippet } from "svelte";

  // Page title, versus-screen style: a huge outlined copy of the title sits
  // behind it.
  let {
    num,
    total = 5,
    title,
    subtitle = "",
    children,
  }: { num: number; total?: number; title: string; subtitle?: string; children?: Snippet } = $props();
</script>

<header class="page-header">
  <div class="ghost-wrap" aria-hidden="true"><span class="ghost">{title}</span></div>
  <div class="heading">
    <span class="tag kicker"><b>0{num}</b> / 0{total}</span>
    <h1>{title}</h1>
    {#if subtitle}<p class="sub">{subtitle}</p>{/if}
  </div>
  {#if children}
    <div class="actions">{@render children()}</div>
  {/if}
</header>

<style>
  .page-header {
    position: relative;
    isolation: isolate;
    display: flex;
    align-items: flex-end;
    flex-wrap: wrap;
    gap: 16px 24px;
    padding: 4px 0 20px;
    border-bottom: 1px solid var(--line);
  }
  .ghost-wrap {
    position: absolute;
    inset: -30px 0 0 0;
    overflow: hidden;
    z-index: -1;
    pointer-events: none;
  }
  .ghost {
    position: absolute;
    right: -6px;
    bottom: -30px;
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 176px;
    line-height: 1;
    text-transform: uppercase;
    white-space: nowrap;
    color: transparent;
    -webkit-text-stroke: 1px rgba(242, 239, 230, 0.07);
  }
  .heading {
    flex: 1;
    min-width: 300px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .kicker b {
    color: var(--volt);
    font-weight: 600;
  }
  .sub {
    max-width: 580px;
    color: var(--text-2);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
</style>
