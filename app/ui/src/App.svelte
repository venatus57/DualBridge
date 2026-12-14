<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { api } from "./lib/api";
  import { locale, t, type Key } from "./lib/i18n.svelte";
  import Icon from "./lib/components/Icon.svelte";
  import { phoneStyle, playerColor, playerStyle } from "./lib/player";
  import { app, dismissToast, init, installUpdate, type Page } from "./lib/store.svelte";
  import Controllers from "./pages/Controllers.svelte";
  import Lighting from "./pages/Lighting.svelte";
  import Party from "./pages/Party.svelte";
  import Profiles from "./pages/Profiles.svelte";
  import Settings from "./pages/Settings.svelte";
  import Welcome from "./pages/Welcome.svelte";

  let error = $state("");
  onMount(() => {
    init().catch((e) => (error = String(e)));
  });

  const NAV: Page[] = ["controllers", "party", "lighting", "profiles", "settings"];
  const SLOTS = [1, 2, 3, 4, 5, 6, 7, 8];
  const bySlot = $derived(new Map(app.controllers.map((c) => [c.slot, c])));
  // Phones take the free plates from the end, like their colors.
  const phoneAt = $derived.by(() => {
    const free = SLOTS.filter((s) => !bySlot.has(s)).reverse();
    return new Map(app.phones.phones.slice(0, free.length).map((p, i) => [free[i], p]));
  });

  const needsSetup = $derived(app.overview?.platform === "windows" && app.overview.virtual_status !== "ready");

  // The room is tinted by player 1's color.
  const ambient = $derived(app.controllers[0] ? playerColor(app.controllers[0]) : "#d9ff3d");

  // Sliding volt plate under the active tab.
  let tabsEl: HTMLElement | undefined = $state();
  let mainEl: HTMLElement | undefined = $state();
  let ind = $state({ x: 0, w: 0, ready: false });

  function placeIndicator() {
    const el = tabsEl?.querySelector<HTMLElement>(`[data-page="${app.page}"]`);
    if (el) ind = { x: el.offsetLeft, w: el.offsetWidth, ready: true };
  }

  $effect(() => {
    if (!tabsEl) return;
    const ro = new ResizeObserver(() => placeIndicator());
    tabsEl.querySelectorAll(".tab").forEach((el) => ro.observe(el));
    document.fonts?.ready.then(() => placeIndicator());
    return () => ro.disconnect();
  });

  $effect(() => {
    void app.page;
    void locale.lang;
    placeIndicator();
  });

  // A new page starts at the top, unless it is about to scroll to a player.
  $effect(() => {
    void app.page;
    untrack(() => {
      if (!app.spotlight) mainEl?.scrollTo({ top: 0 });
    });
  });

  function spotlight(identity: string) {
    app.page = "controllers";
    app.spotlight = identity;
  }

  // Ctrl+1 to Ctrl+5 switch pages.
  function shortcuts(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || app.wizard) return;
    const page = NAV[Number(e.key) - 1];
    if (page) {
      e.preventDefault();
      app.page = page;
    }
  }

  const updateText = $derived(app.overview?.platform === "macos" ? t("update.text.macos") : t("update.text"));

  // Sticky panels (profile list, lighting preview) stop below the banners.
  let bannersHeight = $state(0);
  const hasBanners = $derived(!!app.update || !!app.overview?.conflicts?.length);
</script>

<svelte:window onkeydown={shortcuts} />

<div class="shell" style="--ambient:{ambient}">
  <div class="backdrop" aria-hidden="true">
    <div class="glow"></div>
    <div class="halftone"></div>
    <div class="speed"></div>
  </div>

  <header class="topbar">
    <div class="brand">
      <svg class="mark" viewBox="0 0 36 24" aria-hidden="true">
        <path class="a" d="M10 1h10L10 23H0z" />
        <path class="b" d="M26 1h10L26 23H16z" />
      </svg>
      <span class="wordmark">Dual<b>Bridge</b></span>
      {#if app.overview?.version}<span class="ver">v{app.overview.version}</span>{/if}
    </div>

    <nav class="tabs" bind:this={tabsEl} style="--x:{ind.x}px;--w:{ind.w}px">
      <span class="indicator" class:ready={ind.ready} aria-hidden="true"></span>
      {#each NAV as p, i (p)}
        <button
          class="tab"
          data-page={p}
          class:active={app.page === p}
          aria-current={app.page === p ? "page" : undefined}
          title="Ctrl+{i + 1}"
          onclick={() => (app.page = p)}
        >
          <span class="tab-i">0{i + 1}</span>
          <span class="tab-l">{t(`nav.${p}` as Key)}</span>
          {#if p === "controllers" && app.controllers.length}
            <span class="tab-n">{app.controllers.length}</span>
          {/if}
        </button>
      {/each}
    </nav>

    <div class="status-area">
      {#if app.overview?.demo}
        <span class="chip warn" title={t("demo.banner")}><i></i>{t("status.demo")}</span>
      {:else if needsSetup}
        <button class="chip warn" onclick={() => (app.page = "settings")}><i></i>{t("status.setup")}</button>
      {:else if app.overview}
        <span class="chip ok"><i></i>{t("status.ready")}</span>
      {/if}
    </div>
  </header>

  <main bind:this={mainEl} style="--sticky-top:{hasBanners ? bannersHeight : 0}px">
    {#if hasBanners}
      <div class="banners" bind:clientHeight={bannersHeight}>
        {#if app.update}
          <div class="banner update" role="status">
            <span class="banner-tag">v{app.update.version}</span>
            <div class="banner-text">
              <b>{t("update.available", { v: app.update.version })}</b>
              {#if app.updateProgress !== null}
                <span>{t("update.downloading", { p: app.updateProgress })}</span>
                <div class="bar"><div style="width:{app.updateProgress}%"></div></div>
              {:else}
                <span>{updateText}</span>
              {/if}
            </div>
            {#if app.updateProgress === null}
              <div class="banner-actions">
                <button class="ghost" onclick={() => api.openUrl(app.update!.page)}>{t("update.notes")}</button>
                <button class="ghost" onclick={() => (app.update = null)}>{t("update.later")}</button>
                {#if app.update.asset && !app.updateFailed}
                  <button class="primary" onclick={installUpdate}>{t("update.install")}</button>
                {:else}
                  <button class="primary" onclick={() => api.openUrl(app.update!.page)}>{t("update.noInstaller")}</button>
                {/if}
              </div>
            {/if}
          </div>
        {/if}
        {#if app.overview?.conflicts?.length}
          <div class="banner conflict" role="alert">
            <span class="hazard" aria-hidden="true"></span>
            <div class="banner-text">
              <b>{t("conflict.title", { names: app.overview.conflicts.join(", ") })}</b>
              <span>{t("conflict.text")}</span>
            </div>
          </div>
        {/if}
      </div>
    {/if}

    {#if error}
      <div class="page"><div class="card">{t("common.error", { msg: error })}</div></div>
    {:else if app.ready}
      {#if app.page === "controllers"}
        <Controllers />
      {:else if app.page === "party"}
        <Party />
      {:else if app.page === "lighting"}
        <Lighting />
      {:else if app.page === "profiles"}
        <Profiles />
      {:else}
        <Settings />
      {/if}
    {/if}
  </main>

  <!-- The lobby: eight player plates, like a fighting game's character select. -->
  <footer class="lobby">
    <div class="lobby-title" title={t("lobby.hint")}>
      <span class="tag">{t("lobby.title")}</span>
      <b class="lobby-count">{app.controllers.length + phoneAt.size}<span>/8</span></b>
    </div>
    <div class="plates">
      {#each SLOTS as s (s)}
        {@const c = bySlot.get(s)}
        {@const phone = phoneAt.get(s)}
        <div class="slot">
          {#if phone}
            {#key phone.id}
              <button
                class="plate on phone"
                style={phoneStyle(phone, app.settings.party)}
                title="{t('phones.lobby', { n: phone.number })} · {phone.name}"
                onclick={() => (app.page = "party")}
              >
                <span class="p"><Icon name="phone" size={17} />{phone.number}</span>
                <span class="who">{phone.name}</span>
              </button>
            {/key}
          {:else if c}
            {#key c.identity}
              <button
                class="plate on"
                class:hit={c.input.buttons.length > 0}
                class:low={c.battery.percent <= 15 && c.battery.charging === "discharging"}
                style={playerStyle(c)}
                title="P{s} · {c.name} · {c.battery.percent} %"
                onclick={() => spotlight(c.identity)}
              >
                <span class="p">P{s}</span>
                <span class="who">{c.name}</span>
                <span class="hp"><span style="width:{c.battery.percent}%"></span></span>
              </button>
            {/key}
          {:else}
            <div class="plate free">
              <span class="p">P{s}</span>
              <span class="who">{t("lobby.free")}</span>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  </footer>

  {#if app.ready && app.wizard}
    <Welcome />
  {/if}

  {#if app.toast}
    <div class="toast" class:error={app.toast.error} role="status">
      <span>{app.toast.text}</span>
      <button class="ghost icon close" aria-label="OK" onclick={dismissToast}>✕</button>
    </div>
  {/if}
  <div class="grain" aria-hidden="true"></div>
</div>

<style>
  .shell {
    position: relative;
    isolation: isolate;
    display: grid;
    grid-template-rows: auto 1fr auto;
    grid-template-columns: minmax(0, 1fr);
    height: 100%;
  }

  /* Backdrop ----------------------------------------------------------- */
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: -1;
    overflow: hidden;
    pointer-events: none;
  }
  .glow {
    position: absolute;
    left: -15%;
    bottom: -45%;
    width: 75%;
    height: 90%;
    background: radial-gradient(closest-side, var(--ambient), transparent);
    opacity: 0.09;
    transition: background 0.8s;
  }
  .halftone {
    position: absolute;
    inset: 0;
    background: radial-gradient(circle, rgba(242, 239, 230, 0.08) 1px, transparent 1.6px) 0 0 / 11px 11px;
    mask-image: linear-gradient(118deg, transparent 52%, #000 100%);
  }
  .speed {
    position: absolute;
    inset: 0;
    background: repeating-linear-gradient(102deg, transparent 0 90px, rgba(242, 239, 230, 0.022) 90px 91px);
  }
  .grain {
    position: fixed;
    inset: 0;
    pointer-events: none;
    z-index: 200;
    opacity: 0.05;
    background-image: url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='2' stitchTiles='stitch'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>");
  }

  /* Top bar ------------------------------------------------------------ */
  .topbar {
    position: relative;
    z-index: 10;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 26px;
    height: 62px;
    padding: 0 22px 0 24px;
    background: rgba(9, 9, 11, 0.88);
    border-bottom: 1px solid var(--line);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: none;
  }
  .mark {
    width: 30px;
    height: 20px;
  }
  .mark .a {
    fill: var(--volt);
  }
  .mark .b {
    fill: var(--paper);
  }
  .wordmark {
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 26px;
    line-height: 1;
    text-transform: uppercase;
    letter-spacing: 0.01em;
  }
  .wordmark b {
    font-weight: 900;
    color: var(--volt);
  }
  .ver {
    align-self: flex-start;
    margin-top: 6px;
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 9.5px;
    color: var(--text-3);
  }

  .tabs {
    position: relative;
    display: flex;
    align-items: center;
    gap: 2px;
    height: 100%;
    padding-left: 18px;
    border-left: 1px solid var(--line);
  }
  .tab {
    --b-bg: transparent;
    --b-bg-hover: var(--ink-2);
    position: relative;
    z-index: 1;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 0 17px 0 15px;
    color: var(--text-2);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 64%;
    font-size: 21px;
    line-height: 1;
    letter-spacing: 0.02em;
    text-transform: uppercase;
    transition: color 0.2s;
  }
  .tab:hover {
    color: var(--text);
  }
  .tab.active {
    --b-bg-hover: transparent;
    color: var(--volt-ink);
  }
  .tab-i {
    align-self: flex-start;
    margin-top: 9px;
    font-family: var(--font-mono);
    font-style: normal;
    font-weight: 500;
    font-stretch: 80%;
    font-size: 9px;
    letter-spacing: 0.04em;
    color: var(--text-3);
    transition: color 0.2s;
  }
  .tab.active .tab-i {
    color: color-mix(in srgb, var(--volt-ink) 55%, transparent);
  }
  .tab-n {
    position: relative;
    isolation: isolate;
    padding: 2px 6px 1px;
    font-family: var(--font-mono);
    font-style: normal;
    font-weight: 600;
    font-stretch: 80%;
    font-size: 10.5px;
    color: var(--ink-0);
  }
  .tab-n::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    background: var(--paper);
  }
  .tab.active .tab-n {
    color: var(--volt);
  }
  .tab.active .tab-n::before {
    background: var(--ink-0);
  }
  .indicator {
    position: absolute;
    z-index: 0;
    left: 0;
    top: 50%;
    width: var(--w);
    height: 40px;
    margin-top: -20px;
    transform: translateX(var(--x)) skewX(var(--skew));
    background: var(--volt);
    box-shadow: 0 0 34px -8px var(--volt);
    opacity: 0;
    transition:
      transform 0.38s var(--ease-punch),
      width 0.38s var(--ease-punch),
      opacity 0.2s;
  }
  .indicator.ready {
    opacity: 1;
  }

  .status-area {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .chip {
    --b-bg: var(--ink-2);
    --b-bg-hover: var(--ink-3);
    position: relative;
    isolation: isolate;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 10.5px;
    font-weight: 500;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }
  span.chip::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    background: var(--ink-2);
  }
  .chip i {
    width: 7px;
    height: 7px;
    transform: skewX(var(--skew));
    background: currentColor;
    box-shadow: 0 0 8px currentColor;
  }
  .chip.ok {
    color: var(--ok);
  }
  .chip.ok i {
    animation: beat 2.4s ease-in-out infinite;
  }
  .chip.warn {
    color: var(--warn);
  }
  @keyframes beat {
    50% {
      opacity: 0.3;
    }
  }

  /* Main --------------------------------------------------------------- */
  main {
    position: relative;
    min-height: 0;
    overflow-x: hidden;
    overflow-y: auto;
  }
  .banners {
    position: sticky;
    top: 0;
    z-index: 6;
  }
  .banner {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 10px 24px;
  }
  .banner-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .banner-text b {
    font-weight: 800;
  }
  .banner-text span {
    font-size: 13px;
  }
  .banner-actions {
    display: flex;
    gap: 6px;
  }
  .update {
    background: var(--volt);
    color: var(--volt-ink);
  }
  .update .banner-text span {
    color: color-mix(in srgb, var(--volt-ink) 75%, transparent);
  }
  .banner-tag {
    padding: 4px 10px;
    background: var(--volt-ink);
    color: var(--volt);
    transform: skewX(var(--skew));
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 11px;
    font-weight: 600;
  }
  .update button {
    --b-bg: transparent;
    --b-bg-hover: rgba(14, 18, 0, 0.12);
    color: var(--volt-ink);
  }
  .update button.primary {
    --b-bg: var(--ink-0);
    --b-bg-hover: var(--ink-3);
    color: var(--volt);
  }
  .update button.primary:hover::before {
    box-shadow: none;
  }
  .bar {
    height: 5px;
    max-width: 440px;
    margin-top: 3px;
    background: rgba(14, 18, 0, 0.2);
    transform: skewX(var(--skew));
  }
  .bar > div {
    height: 100%;
    background: var(--volt-ink);
    transition: width 0.2s;
  }
  .conflict {
    background: var(--hot);
    color: #fff;
    padding-left: 0;
  }
  .conflict .banner-text span {
    color: rgba(255, 255, 255, 0.85);
  }
  .hazard {
    align-self: stretch;
    width: 52px;
    margin: -10px 0;
    background: repeating-linear-gradient(-55deg, rgba(0, 0, 0, 0.55) 0 9px, transparent 9px 18px);
  }

  /* Lobby -------------------------------------------------------------- */
  .lobby {
    position: relative;
    z-index: 10;
    display: flex;
    align-items: stretch;
    gap: 18px;
    height: 74px;
    padding: 10px 24px 12px;
    background: linear-gradient(180deg, rgba(15, 15, 19, 0.94), var(--ink-0));
    border-top: 1px solid var(--line);
  }
  .lobby-title {
    flex: none;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 3px;
    min-width: 58px;
    cursor: help;
  }
  .lobby-count {
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 32px;
    line-height: 0.85;
  }
  .lobby-count span {
    font-size: 18px;
    color: var(--text-3);
  }
  .plates {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(8, minmax(0, 1fr));
    gap: 9px;
    padding: 0 6px;
  }
  .slot {
    position: relative;
    min-width: 0;
  }
  .plate {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: flex-start;
    gap: 1px;
    padding: 4px 12px 8px 14px;
    text-align: left;
  }
  .plate .p {
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 25px;
    line-height: 0.9;
  }
  .plate .who {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 10.5px;
    font-weight: 700;
    font-stretch: 80%;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  .plate.on {
    --b-bg: var(--pc);
    --b-bg-hover: var(--pc);
    color: var(--pc-ink);
    animation: slam 0.55s var(--ease-punch) both;
  }
  .plate.on::before {
    transition:
      background 0.4s,
      box-shadow 0.25s,
      filter 0.25s;
  }
  .plate.on:hover::before {
    filter: brightness(1.12);
  }
  .plate.on .who {
    opacity: 0.8;
  }
  /* A button pressed on that controller lights its plate up at once. */
  .plate.hit::before {
    filter: brightness(1.22);
    box-shadow:
      0 0 0 2px var(--paper),
      0 0 28px -2px var(--pc);
    transition: none;
  }
  .plate .hp {
    position: absolute;
    left: 15px;
    right: 18px;
    bottom: 7px;
    height: 3px;
    transform: skewX(var(--skew));
    background: color-mix(in srgb, var(--pc-ink) 22%, transparent);
  }
  .plate .hp span {
    display: block;
    height: 100%;
    background: var(--pc-ink);
  }
  .plate.low .hp span {
    animation: low 1.1s steps(2, jump-none) infinite;
  }
  .plate.phone .p {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
  .plate.free {
    isolation: isolate;
    color: var(--text-3);
  }
  .plate.free::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    border: 1px dashed var(--line-2);
    background: repeating-linear-gradient(102deg, transparent 0 7px, rgba(242, 239, 230, 0.025) 7px 8px);
  }
  .plate.free .p {
    color: transparent;
    -webkit-text-stroke: 1px var(--text-3);
  }
  .plate.free .who {
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-weight: 500;
    font-size: 9.5px;
    letter-spacing: 0.12em;
  }
  @keyframes slam {
    0% {
      opacity: 0;
      transform: translateY(-16px) scale(1.3);
    }
    55% {
      opacity: 1;
      transform: translateY(2px) scale(0.96);
    }
    100% {
      transform: none;
    }
  }
  @keyframes low {
    50% {
      opacity: 0.25;
    }
  }

  /* Narrow windows: tighter top bar and lobby. */
  @media (max-width: 1080px) {
    .topbar {
      gap: 16px;
      padding: 0 16px 0 18px;
    }
    .ver,
    .tab-i {
      display: none;
    }
    .tabs {
      padding-left: 10px;
    }
    .tab {
      padding: 0 12px;
    }
    .lobby {
      gap: 14px;
      padding: 10px 16px 12px 18px;
    }
    .plates {
      gap: 7px;
    }
  }

  /* Toast -------------------------------------------------------------- */
  .toast {
    position: fixed;
    left: 50%;
    bottom: 96px;
    z-index: 100;
    isolation: isolate;
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: min(640px, 80vw);
    padding: 9px 12px 9px 24px;
    color: var(--ink-0);
    font-weight: 700;
    transform: translateX(-50%);
    animation: toast 0.35s var(--ease-punch);
  }
  .toast .close {
    --b-bg-hover: rgba(0, 0, 0, 0.14);
    flex: none;
    padding: 9px 8px;
    color: inherit;
    font-size: 11px;
    opacity: 0.6;
  }
  .toast .close:hover {
    opacity: 1;
  }
  .toast::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    background: var(--paper);
    box-shadow:
      6px 6px 0 var(--volt),
      var(--shadow);
  }
  .toast.error {
    color: #fff;
  }
  .toast.error::before {
    background: var(--hot);
    box-shadow:
      6px 6px 0 rgba(0, 0, 0, 0.5),
      var(--shadow);
  }
  @keyframes toast {
    from {
      opacity: 0;
      transform: translate(-50%, 14px) scale(0.96);
    }
  }
</style>
