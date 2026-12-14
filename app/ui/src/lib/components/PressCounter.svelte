<script lang="ts">
  import { api } from "../api";
  import { buttonLabel, isFace } from "../buttons";
  import { t } from "../i18n.svelte";
  import { toast } from "../store.svelte";
  import type { ControllerView } from "../types";
  import Icon from "./Icon.svelte";

  // The press counter: every press of one button on this controller counts,
  // with the presses per second and the best so far. The button is picked
  // in a list, or by pressing it on the controller.
  let { c }: { c: ControllerView } = $props();

  const ARROWS: Record<string, string> = { dpad_up: "↑", dpad_down: "↓", dpad_left: "←", dpad_right: "→" };
  const label = (b: string) => ARROWS[b] ?? buttonLabel(c.model, b);

  const buttons = $derived.by(() => {
    const list = ["cross", "circle", "square", "triangle", "l1", "r1", "l2", "r2", "l3", "r3"];
    list.push("dpad_up", "dpad_down", "dpad_left", "dpad_right", "share", "options", "ps", "touchpad");
    if (c.model === "dual_sense" || c.model === "dual_sense_edge") list.push("mute");
    if (c.model === "dual_sense_edge") list.push("left_fn", "right_fn", "left_paddle", "right_paddle");
    return list;
  });

  const counter = $derived(c.counter);
  const face = $derived(counter?.button ? isFace(counter.button) && c.model !== "switch_pro" : false);

  function run(p: Promise<unknown>) {
    p.catch((e) => toast(t("common.error", { msg: String(e) }), true));
  }
</script>

<div class="counter" aria-label={t("counter.title")}>
  {#if !counter}
    <div class="pick">
      <span class="tag">{t("counter.title")}</span>
      <p class="intro">{t("counter.intro")}</p>
      <button class="primary" onclick={() => run(api.counterCapture(c.identity))}>
        <Icon name="target" size={15} />
        {t("counter.capture")}
      </button>
      <select aria-label={t("counter.choose")} value="" onchange={(e) => run(api.counterSet(c.identity, e.currentTarget.value))}>
        <option value="" disabled>{t("counter.choose")}</option>
        {#each buttons as b (b)}
          <option value={b}>{label(b)}</option>
        {/each}
      </select>
    </div>
  {:else if counter.button === null}
    <div class="waiting">
      <span class="ring" aria-hidden="true"><Icon name="target" size={30} /></span>
      <b>{t("counter.waiting")}</b>
      <span class="hint">{t("counter.waiting.hint")}</span>
      <button class="ghost" onclick={() => run(api.counterSet(c.identity, null))}>{t("counter.cancel")}</button>
    </div>
  {:else}
    <div class="live">
      <span class="which" class:face>{label(counter.button)}</span>
      {#key counter.count}
        <span class="count" class:bump={counter.count > 0}>{counter.count}</span>
      {/key}
      <div class="stats">
        <span><b>{counter.speed}</b> {t("counter.perSecond")}</span>
        <span class="best"><Icon name="trophy" size={13} />{t("counter.best")} <b>{counter.best}</b> {t("counter.perSecond")}</span>
      </div>
      <div class="row">
        <button onclick={() => run(api.counterReset(c.identity))}>{t("counter.reset")}</button>
        <button onclick={() => run(api.counterCapture(c.identity))}>{t("counter.change")}</button>
        <button class="ghost" onclick={() => run(api.counterSet(c.identity, null))}>{t("counter.stop")}</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .counter {
    position: relative;
    width: 330px;
    max-width: 100%;
    /* Same frame as the controller view it replaces. */
    aspect-ratio: 1600 / 1268;
    display: grid;
    place-items: center;
    text-align: center;
  }
  .pick,
  .waiting,
  .live {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }
  .intro {
    max-width: 250px;
    margin: 0 0 4px;
    color: var(--text-2);
    font-size: 13px;
    line-height: 1.4;
  }
  .pick select {
    width: 200px;
  }

  .ring {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    color: var(--pc);
    animation: ring 1.2s var(--ease-out) infinite;
  }
  @keyframes ring {
    0% {
      transform: scale(0.85);
      opacity: 0.4;
    }
    40% {
      transform: scale(1.05);
      opacity: 1;
    }
    100% {
      transform: scale(0.85);
      opacity: 0.4;
    }
  }
  .waiting b {
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 850;
    font-stretch: 68%;
    font-size: 22px;
    text-transform: uppercase;
  }
  .waiting .hint {
    max-width: 240px;
  }

  /* The button counted, as a key cap in the player's color. */
  .which {
    position: relative;
    isolation: isolate;
    padding: 3px 14px;
    color: var(--pc-ink);
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 15px;
    font-weight: 700;
  }
  .which.face {
    font-family: var(--font-body);
    font-size: 19px;
    line-height: 1.15;
  }
  .which::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    background: var(--pc);
    box-shadow: 0 0 18px -4px var(--pc);
  }
  .count {
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 110px;
    line-height: 0.85;
    font-variant-numeric: tabular-nums;
    text-shadow: 0 0 40px color-mix(in srgb, var(--pc) 45%, transparent);
  }
  /* Each press punches the number. */
  .count.bump {
    animation: bump 0.2s var(--ease-punch);
  }
  @keyframes bump {
    from {
      transform: scale(1.14);
      color: var(--pc);
    }
  }
  .stats {
    display: flex;
    gap: 16px;
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 11px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-2);
  }
  .stats b {
    color: var(--text);
    font-size: 14px;
  }
  .best {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .best :global(svg) {
    color: var(--warn);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    margin-top: 4px;
  }
  .row button {
    padding: 6px 12px;
    font-size: 12.5px;
  }
</style>
