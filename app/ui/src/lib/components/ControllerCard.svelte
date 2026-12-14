<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../api";
  import { contrastText, toHex } from "../color";
  import { t } from "../i18n.svelte";
  import { teamName, teamOf } from "../party";
  import { ledPattern, lightingOf, playerColor } from "../player";
  import { app, change, toast } from "../store.svelte";
  import type { ControllerView, PowerOffError } from "../types";
  import ControllerMirror from "./ControllerMirror.svelte";
  import Icon from "./Icon.svelte";
  import InputHistory from "./InputHistory.svelte";
  import PressCounter from "./PressCounter.svelte";

  // A player card: the controller's number, name and battery bar, and a live
  // mirror of everything pressed on it.
  let { c }: { c: ControllerView } = $props();

  let renaming = $state(false);
  /** What the stage shows: the controller, its input history or its press counter. */
  type View = "mirror" | "history" | "counter";
  let view: View = $state("mirror");
  const toggleView = (v: View) => (view = view === v ? "mirror" : v);
  let newName = $state("");
  let el: HTMLElement | undefined = $state();
  let spot = $state(false);

  const pc = $derived(playerColor(c));
  const ink = $derived(contrastText(pc));
  const battery = $derived(c.battery);
  const batteryClass = $derived(
    battery.charging === "error" ? "bad" : battery.percent <= 15 && battery.charging === "discharging" ? "bad" : battery.percent <= 30 ? "warn" : "ok",
  );
  const charging = $derived(battery.charging === "charging" || battery.charging === "full");
  const batteryState = $derived(
    battery.charging === "charging"
      ? t("controller.battery.charging")
      : battery.charging === "full"
        ? t("controller.battery.full")
        : battery.charging === "error"
          ? t("controller.battery.error")
          : "",
  );
  const leds = $derived(ledPattern(lightingOf(c, app.settings), c.slot, battery.percent));
  // Party mode: the player's team.
  const team = $derived(app.settings.party.enabled ? teamOf(app.settings.party, c.identity) : -1);
  const ms = (ns: number) => (ns / 1e6).toFixed(ns < 1e6 ? 3 : 2);

  // The latency readout is refreshed twice a second: the average moves with
  // every report, and digits changing 60 times a second can't be read.
  let latency = $state({ avg: 0, max: 0 });
  const readLatency = () => (latency = untrack(() => ({ avg: c.latency.avg_ns, max: c.latency.max_ns })));
  $effect(() => {
    readLatency();
    const timer = setInterval(readLatency, 500);
    return () => clearInterval(timer);
  });

  async function resetLatency() {
    await api.resetLatency(c.slot);
    latency = { ...latency, max: 0 };
  }
  const gameProfile = $derived(app.overview?.active_game_profile ?? null);
  const wired = $derived(c.transport === "usb");
  // Slots stay packed: the last player has nobody to swap places with.
  const isLast = $derived(c.slot >= app.controllers.length);

  // Clicking this player in the lobby strip scrolls here and flashes the card.
  // Only `app.spotlight` is tracked: `c` changes with every input update.
  $effect(() => {
    const wanted = app.spotlight;
    const identity = untrack(() => c.identity);
    if (wanted !== identity || !el) return;
    el.scrollIntoView({ behavior: "smooth", block: "center" });
    spot = true;
    const timer = setTimeout(() => {
      spot = false;
      if (app.spotlight === identity) app.spotlight = null;
    }, 1400);
    return () => clearTimeout(timer);
  });

  async function powerOff() {
    try {
      await api.powerOff(c.slot);
    } catch (e) {
      const err = e as PowerOffError;
      if (err.kind === "usb") toast(t("controller.powerOff.usb"), true);
      else if (err.kind === "unsupported") toast(t("controller.powerOff.unsupported"), true);
      else if (err.kind === "failed") toast(t("controller.powerOff.failed", { msg: err.message }), true);
    }
  }

  async function toggleMouse() {
    const on = !c.touch_mouse;
    if (await change(api.setTouchMouse(c.identity, on))) toast(t(on ? "mouse.on" : "mouse.off"));
  }

  function startRename() {
    newName = c.name;
    renaming = true;
  }

  async function commitRename() {
    // Enter and the blur that follows both end up here: once is enough.
    if (!renaming) return;
    renaming = false;
    if (newName.trim() !== c.name) await change(api.renameController(c.identity, newName));
  }

  function renameKey(e: KeyboardEvent) {
    if (e.key === "Enter") commitRename();
    else if (e.key === "Escape") renaming = false;
  }
</script>

<article class="player" class:spot bind:this={el} style="--pc:{pc};--pc-ink:{ink}">
  <header>
    <div class="pnum" title={t("controller.slot", { n: c.slot })}><span>P{c.slot}</span></div>
    <div class="ident">
      {#if renaming}
        <!-- svelte-ignore a11y_autofocus -->
        <input
          type="text"
          bind:value={newName}
          autofocus
          maxlength="40"
          onblur={commitRename}
          onkeydown={renameKey}
        />
      {:else}
        <h2>
          <span class="name">{c.name}</span>
          <button class="ghost icon rename" onclick={startRename} title={t("controller.rename")} aria-label={t("controller.rename")}>
            <Icon name="edit" size={14} />
          </button>
        </h2>
      {/if}
      <div class="meta">
        <span class="badge">{c.model_name}</span>
        <span class="badge">
          <Icon name={c.transport === "usb" ? "usb" : "bluetooth"} size={12} />
          {c.transport === "usb" ? "USB" : "Bluetooth"}
        </span>
        {#if c.custom_lighting}
          <span class="badge"><Icon name="light" size={12} />{t("controller.customLighting")}</span>
        {/if}
        {#if c.mic_muted}
          <span class="badge warn"><Icon name="mic" size={12} />{t("controller.micMuted")}</span>
        {/if}
        {#if c.touch_mouse}
          <span class="badge ok" title={t("mouse.hint")}><Icon name="mouse" size={12} />{t("mouse.badge")}</span>
        {/if}
      </div>
    </div>
    <div class="moves">
      <button class="icon ghost" disabled={c.slot <= 1} onclick={() => api.swapSlots(c.slot, c.slot - 1)} title={t("controller.moveLeft")} aria-label={t("controller.moveLeft")}>
        <Icon name="left" size={16} />
      </button>
      <button class="icon ghost" disabled={isLast} onclick={() => api.swapSlots(c.slot, c.slot + 1)} title={t("controller.moveRight")} aria-label={t("controller.moveRight")}>
        <Icon name="right" size={16} />
      </button>
    </div>
  </header>

  <!-- Battery as a fighting-game health bar. -->
  <div class="hp {batteryClass}" class:charging title="{t('controller.battery')} {battery.percent} %">
    <span class="tag">{t("controller.battery")}</span>
    <div class="hp-bar"><span class="hp-fill" style="width:{battery.percent}%"></span></div>
    <span class="hp-num">{battery.percent}<small>%</small></span>
    {#if batteryState}
      <span class="hp-state">{#if charging}<Icon name="bolt" size={13} />{/if}{batteryState}</span>
    {/if}
  </div>

  <div class="stage">
    <span class="ghost-num" aria-hidden="true">P{c.slot}</span>
    {#if team >= 0}
      {@const tc = toHex(app.settings.party.teams[team].color)}
      <button class="team" style="--tc:{tc};--tc-ink:{contrastText(tc)}" title={t("nav.party")} onclick={() => (app.page = "party")}>
        {teamName(app.settings.party, team)}
      </button>
    {/if}
    {#if view === "history"}
      <InputHistory {c} />
    {:else if view === "counter"}
      <PressCounter {c} />
    {:else}
      <ControllerMirror model={c.model} input={c.input} color={pc} light={c.lightbar} {leds} width={330} />
    {/if}
    <div class="views">
      <button
        class="ghost icon"
        class:on={view === "history"}
        aria-pressed={view === "history"}
        title={view === "history" ? t("history.hide") : `${t("history.show")} · ${t("history.hint")}`}
        aria-label={view === "history" ? t("history.hide") : t("history.show")}
        onclick={() => toggleView("history")}
      >
        <Icon name="history" size={17} />
      </button>
      <!-- A dot while something is counted, even with another view shown. -->
      <button
        class="ghost icon"
        class:on={view === "counter"}
        class:counting={c.counter !== null && view !== "counter"}
        aria-pressed={view === "counter"}
        title={view === "counter" ? t("history.hide") : `${t("counter.show")} · ${t("counter.hint")}`}
        aria-label={view === "counter" ? t("history.hide") : t("counter.show")}
        onclick={() => toggleView("counter")}
      >
        <Icon name="target" size={17} />
      </button>
    </div>
  </div>

  <div class="controls">
    <label class="profile">
      <span class="tag">{t("controller.profile")}</span>
      <select
        value={app.settings.assignments[c.identity] ?? app.settings.profiles[0].name}
        onchange={(e) => change(api.assignProfile(c.identity, e.currentTarget.value))}
      >
        {#each app.settings.profiles as p (p.name)}
          <option value={p.name}>{p.name}</option>
        {/each}
      </select>
    </label>
    {#if gameProfile}
      <span class="badge ok" title={t("controller.gameProfile")}><Icon name="game" size={12} />{gameProfile}</span>
    {/if}
    <div class="spacer"></div>
    <div class="actions">
      <button
        onclick={() => {
          app.lightingTarget = c.identity;
          app.page = "lighting";
        }}
      >
        <Icon name="light" size={15} />
        {t("controller.editLighting")}
      </button>
      {#if c.touch_mouse !== null}
        <button class="mouse" class:on={c.touch_mouse} aria-pressed={c.touch_mouse} onclick={toggleMouse} title={t("mouse.hint")}>
          <Icon name="mouse" size={15} />
          {t("mouse.button")}
        </button>
      {/if}
      <button onclick={() => api.identify(c.slot)} title={t("controller.identify.hint")}>
        <Icon name="pulse" size={15} />
        {t("controller.identify")}
      </button>
      <button class="power" disabled={wired} onclick={powerOff} title={wired ? t("controller.powerOff.usb") : t("controller.powerOff.hint")}>
        <Icon name="power" size={15} />
        {t("controller.powerOff")}
      </button>
    </div>
  </div>

  <footer>
    {#if c.has_virtual}
      <span class="status ok"><i></i>{t("controller.virtual.ok")}</span>
    {:else if c.virtual_error}
      <span class="status bad" title={c.virtual_error}><i></i>{t("controller.virtual.error")}</span>
    {:else}
      <span class="status off"><i></i>{t("controller.virtual.off")}</span>
    {/if}
    <div class="spacer"></div>
    <button class="latency ghost" title={t("controller.latency.hint")} onclick={resetLatency}>
      <span class="tag">{t("controller.latency")}</span>
      <b class="num">{ms(latency.avg)}</b><span class="num dim">/ {ms(latency.max)} ms</span>
    </button>
  </footer>
</article>

<style>
  .player {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px 22px 14px;
    background:
      linear-gradient(180deg, color-mix(in srgb, var(--pc) 8%, transparent), transparent 220px),
      var(--ink-1);
    border: 1px solid var(--line);
    border-top: 3px solid var(--pc);
    transition: border-color 0.5s;
  }
  .player.spot {
    animation: spot 1.3s var(--ease-out);
  }
  @keyframes spot {
    0%,
    30% {
      box-shadow:
        0 0 0 2px var(--pc),
        0 0 60px -8px var(--pc);
      transform: scale(1.012);
    }
  }

  /* Header: the player number hangs from the top edge like a jersey number. */
  header {
    display: flex;
    align-items: flex-start;
    gap: 16px;
  }
  .pnum {
    position: relative;
    isolation: isolate;
    flex: none;
    margin: -21px 0 0 4px;
    padding: 12px 15px 6px 13px;
    color: var(--pc-ink);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 44px;
    line-height: 0.9;
  }
  .pnum::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    transform-origin: top;
    background: var(--pc);
    box-shadow: 0 10px 30px -10px var(--pc);
    transition: background 0.5s;
  }
  .ident {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 2px;
  }
  .ident h2 {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 24px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding-right: 0.1em;
  }
  .rename {
    opacity: 0;
    transition: opacity 0.15s;
  }
  .player:hover .rename,
  .rename:focus-visible {
    opacity: 0.75;
  }
  /* Switches the stage between the controller, its input history and its
     press counter. */
  .views {
    position: absolute;
    top: 10px;
    right: 22px;
    z-index: 2;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .views button {
    color: var(--text-2);
  }
  .views button:hover,
  .views button.on {
    color: var(--pc);
  }
  .views button.counting::after {
    content: "";
    position: absolute;
    top: 5px;
    right: 5px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--pc);
    box-shadow: 0 0 8px var(--pc);
  }

  /* Party mode: the player's team, flagged on the stage. */
  .team {
    --b-bg: var(--tc);
    --b-bg-hover: color-mix(in srgb, var(--tc) 85%, #fff);
    position: absolute;
    top: 12px;
    left: 26px;
    z-index: 2;
    padding: 5px 12px 4px;
    color: var(--tc-ink);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 64%;
    font-size: 14px;
    line-height: 1;
    letter-spacing: 0.03em;
    text-transform: uppercase;
  }
  .team::before {
    box-shadow: 0 0 22px -6px var(--tc);
  }
  .meta {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    padding-left: 2px;
  }
  .moves {
    display: flex;
    gap: 2px;
    margin-right: -6px;
  }

  /* Health bar. */
  .hp {
    --hpc: var(--ok);
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .hp.warn {
    --hpc: var(--warn);
  }
  .hp.bad {
    --hpc: var(--hot);
  }
  .hp-bar {
    position: relative;
    flex: 1;
    height: 12px;
    overflow: hidden;
    /* Clips exactly: on a slanted box, `overflow` alone lets a hairline of
       the fill's color show under the bar at 100 % display scaling. */
    clip-path: inset(0);
    transform: skewX(var(--skew));
    background: var(--ink-3);
  }
  /* Segment gaps every 10 %. */
  .hp-bar::after {
    content: "";
    position: absolute;
    inset: 0;
    background: repeating-linear-gradient(90deg, transparent 0 calc(10% - 2px), var(--ink-1) calc(10% - 2px) 10%);
  }
  .hp-fill {
    position: absolute;
    inset: 0 auto 0 0;
    background-color: var(--hpc);
    box-shadow: 0 0 14px var(--hpc);
    transition:
      width 0.6s var(--ease-out),
      background-color 0.3s;
  }
  /* A sheen sweeps the bar while charging. It moves with a transform, which
     the compositor animates without repainting anything. */
  .hp.charging .hp-fill {
    overflow: hidden;
  }
  .hp.charging .hp-fill::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(100deg, transparent 30%, rgba(255, 255, 255, 0.6) 50%, transparent 70%);
    animation: sheen 1.8s linear infinite;
  }
  .hp.bad:not(.charging) .hp-fill {
    animation: low 1.1s steps(2, jump-none) infinite;
  }
  .hp-num {
    min-width: 44px;
    text-align: right;
    color: var(--hpc);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 26px;
    line-height: 1;
  }
  .hp-num small {
    font-size: 15px;
    margin-left: 1px;
  }
  .hp-state {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--hpc);
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 10px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    white-space: nowrap;
  }
  @keyframes sheen {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(100%);
    }
  }
  @keyframes low {
    50% {
      opacity: 0.35;
    }
  }

  /* Stage: the live controller over a giant outlined player number. */
  .stage {
    position: relative;
    display: grid;
    place-items: center;
    margin: 0 -22px;
    /* Room below for the controller's shadow. */
    padding: 12px 22px 22px;
    overflow: hidden;
    background:
      radial-gradient(55% 75% at 50% 50%, color-mix(in srgb, var(--pc) 15%, transparent), transparent 72%),
      repeating-linear-gradient(102deg, transparent 0 26px, rgba(242, 239, 230, 0.03) 26px 27px);
    border-block: 1px solid var(--line);
  }
  .ghost-num {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 230px;
    line-height: 0.8;
    color: transparent;
    -webkit-text-stroke: 2px color-mix(in srgb, var(--pc) 24%, transparent);
    pointer-events: none;
    user-select: none;
  }
  .stage :global(.mirror) {
    position: relative;
  }

  .controls {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px 12px;
  }
  .profile {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .profile select {
    min-width: 150px;
  }
  .actions {
    display: flex;
    gap: 7px;
    flex-wrap: wrap;
  }
  .actions button {
    padding: 8px 14px;
  }
  .power:not(:disabled):hover {
    color: var(--hot);
  }
  /* The touchpad moves the mouse: the button stays lit. */
  .mouse.on {
    --b-bg: var(--pc);
    --b-bg-hover: color-mix(in srgb, var(--pc) 85%, #fff);
    color: var(--pc-ink);
  }

  footer {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    font-size: 12.5px;
    padding-top: 12px;
    border-top: 1px dashed var(--line-2);
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    font-weight: 550;
  }
  .status i {
    width: 8px;
    height: 8px;
    transform: skewX(var(--skew));
    background: currentColor;
    box-shadow: 0 0 10px currentColor;
  }
  .status.ok {
    color: var(--ok);
  }
  .status.ok i {
    animation: beat 2.4s ease-in-out infinite;
  }
  .status.bad {
    color: var(--hot);
  }
  .status.off {
    color: var(--text-2);
  }
  .status.off i {
    background: var(--text-3);
    box-shadow: none;
  }
  .latency {
    display: inline-flex;
    align-items: baseline;
    gap: 7px;
    margin: -4px -8px;
    padding: 4px 8px;
    font-size: inherit;
    font-weight: inherit;
    color: inherit;
  }
  .latency b {
    color: var(--text);
    font-weight: 500;
    font-size: 12.5px;
  }
  .dim {
    color: var(--text-3);
    font-size: 12px;
  }
  @keyframes beat {
    50% {
      opacity: 0.35;
    }
  }
</style>
