<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../api";
  import { buttonLabel, DIR_ANGLE, isFace } from "../buttons";
  import { t } from "../i18n.svelte";
  import type { ControllerView, HistoryView } from "../types";

  // The fighting-game input display: the last inputs, newest on top, with
  // how many frames (1/60 s) each one lasted. The time between two presses
  // shows as a neutral row.
  let { c, rows = 14 }: { c: ControllerView; rows?: number } = $props();

  let view: HistoryView | null = $state(null);
  /** Backend time at the last fetch, and when that was here. */
  let fetched = { now: 0, at: 0 };
  /** The current input's duration so far, ticking while it lasts. */
  let liveMs = $state(0);

  const frames = (ms: number) => Math.max(1, Math.round((ms * 60) / 1000));

  const list = $derived.by(() => {
    const e = view?.entries ?? [];
    const out = [];
    for (let i = e.length - 1; i >= 0 && out.length < rows; i--) {
      const cur = e[i];
      const prev = e[i - 1];
      const end = i === e.length - 1 ? null : e[i + 1].t;
      out.push({
        // Times only grow and an input is only recorded when it changes.
        key: `${cur.t}:${cur.dir}:${cur.buttons.join()}`,
        dir: cur.dir,
        buttons: cur.buttons.map((b) => ({ name: b, fresh: !prev?.buttons.includes(b) })),
        ms: end === null ? null : end - cur.t,
        live: end === null,
      });
    }
    return out;
  });

  onMount(() => {
    let lastInputs = -1;
    let busy = false;
    let raf = 0;
    const fetch = async () => {
      if (busy) return;
      busy = true;
      try {
        const v = await api.inputHistory(c.identity);
        view = v;
        if (v) fetched = { now: v.now, at: performance.now() };
      } finally {
        busy = false;
      }
    };
    // New inputs are fetched as they come (the card's live snapshot says
    // when); the current one's duration ticks locally.
    const poll = setInterval(() => {
      if (c.inputs !== lastInputs) {
        lastInputs = c.inputs;
        fetch();
      }
    }, 33);
    const tick = () => {
      const e = view?.entries;
      if (e?.length) liveMs = fetched.now + (performance.now() - fetched.at) - e[e.length - 1].t;
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => {
      clearInterval(poll);
      cancelAnimationFrame(raf);
    };
  });
</script>

<div class="history" aria-label={t("history.title")}>
  <div class="cols tag" aria-hidden="true">
    <span>{t("history.frames")}</span>
    <span>{t("history.input")}</span>
  </div>
  {#if list.length === 0}
    <p class="empty hint">{t("history.empty")}</p>
  {:else}
    <ol>
      {#each list as row (row.key)}
        {@const f = frames(row.live ? liveMs : (row.ms ?? 0))}
        <li class:live={row.live} class:neutral={row.dir === 5 && row.buttons.length === 0}>
          <span class="f num">{f > 999 ? "999+" : f}</span>
          <span class="dir" title={String(row.dir)}>
            {#if row.dir === 5}
              <i class="dot"></i>
            {:else}
              <svg viewBox="0 0 24 24" style="transform:rotate({DIR_ANGLE[row.dir]}deg)" aria-hidden="true">
                <path d="M4 12h13M12 6l6 6-6 6" />
              </svg>
            {/if}
          </span>
          <span class="buttons">
            {#each row.buttons as b (b.name)}
              <b class="btn" class:fresh={b.fresh} class:face={isFace(b.name) && c.model !== "switch_pro"}>{buttonLabel(c.model, b.name)}</b>
            {/each}
          </span>
        </li>
      {/each}
    </ol>
  {/if}
</div>

<style>
  .history {
    position: relative;
    width: 330px;
    max-width: 100%;
    /* Same frame as the controller view it replaces. */
    aspect-ratio: 1600 / 1268;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow: hidden;
    mask-image: linear-gradient(180deg, #000 75%, transparent);
  }
  .cols {
    display: grid;
    grid-template-columns: 52px 1fr;
    gap: 10px;
    padding: 0 8px;
  }
  .empty {
    margin: auto;
    text-align: center;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  li {
    display: grid;
    grid-template-columns: 52px 26px 1fr;
    align-items: center;
    gap: 10px;
    min-height: 26px;
    padding: 2px 8px;
    background: var(--ink-2);
    animation: slide 0.16s var(--ease-out);
  }
  li.live {
    background: color-mix(in srgb, var(--pc) 14%, var(--ink-2));
    box-shadow: inset 3px 0 0 var(--pc);
  }
  li.neutral {
    background: transparent;
  }
  .f {
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 12px;
    font-weight: 600;
    text-align: right;
    color: var(--text-2);
  }
  li.live .f {
    color: var(--pc);
  }
  .dir {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    color: var(--text);
  }
  .dir svg {
    width: 20px;
    height: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--text-3);
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    min-width: 0;
  }
  .btn {
    position: relative;
    isolation: isolate;
    padding: 2px 7px;
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-2);
  }
  .btn::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    background: var(--ink-4);
  }
  .btn.face {
    font-family: var(--font-body);
    font-size: 13px;
    line-height: 1.1;
  }
  /* Just pressed: in the player's color. Still held from before: dim. */
  .btn.fresh {
    color: var(--pc-ink);
  }
  .btn.fresh::before {
    background: var(--pc);
    box-shadow: 0 0 12px -3px var(--pc);
  }
  @keyframes slide {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
</style>
