<script lang="ts">
  import { api } from "../lib/api";
  import ColorInput from "../lib/components/ColorInput.svelte";
  import ControllerMirror from "../lib/components/ControllerMirror.svelte";
  import Icon from "../lib/components/Icon.svelte";
  import { toHex } from "../lib/color";
  import { SLOT_COLORS } from "../lib/defaults";
  import { t } from "../lib/i18n.svelte";
  import { playerColor } from "../lib/player";
  import { app, change, refreshOverview, saveProfileSoon, flushProfile } from "../lib/store.svelte";
  import type { Rgb } from "../lib/types";

  let step = $state(0);
  const STEPS = 5;
  const o = $derived(app.overview);

  let slotColors = $state(true);
  let color: Rgb = $state({ r: 0, g: 64, b: 255 });
  const found = $derived(app.controllers[0]);
  const previewColor = $derived(slotColors ? toHex(SLOT_COLORS[0]) : toHex(color));

  async function finish() {
    const p = app.settings.profiles[0];
    p.lighting.effect = slotColors ? { type: "slot_color" } : { type: "static", color };
    saveProfileSoon(p);
    await flushProfile();
    await change(api.setPreferences({ first_run_done: true }));
    app.wizard = false;
  }

  async function skip() {
    await change(api.setPreferences({ first_run_done: true }));
    app.wizard = false;
  }

  // On the driver step, look again every two seconds while something is
  // missing: the line turns green by itself once its installer is done.
  $effect(() => {
    if (step !== 1 || o?.platform !== "windows") return;
    if (o.virtual_status === "ready" && o.hidhide_installed) return;
    const id = setInterval(() => refreshOverview().catch(() => {}), 2000);
    return () => clearInterval(id);
  });

  // Enter moves on (except from a button or a field, which use it already).
  function keys(e: KeyboardEvent) {
    const tag = (e.target as HTMLElement | null)?.tagName;
    if (e.key !== "Enter" || tag === "BUTTON" || tag === "INPUT" || tag === "SELECT") return;
    e.preventDefault();
    if (step < STEPS - 1) step++;
    else finish();
  }
</script>

<svelte:window onkeydown={keys} />

<div class="overlay">
  <div class="backdrop" aria-hidden="true">
    <span class="band"></span>
    <span class="band thin"></span>
  </div>

  <div class="wizard">
    <span class="step-num" aria-hidden="true">0{step + 1}</span>

    <div class="top">
      <span class="brand">Dual<b>Bridge</b></span>
      <div class="progress" aria-hidden="true">
        {#each Array(STEPS) as _, i (i)}
          <span class:done={i < step} class:current={i === step}></span>
        {/each}
      </div>
      <span class="tag">{t("welcome.step", { n: step + 1, total: STEPS })}</span>
    </div>

    {#key step}
      <div class="body">
        {#if step === 0}
          <ControllerMirror model="dual_sense" color="#d9ff3d" light="#d9ff3d" leds={0b00100} width={280} hud={false} />
          <h1>{t("welcome.step1.title")}</h1>
          <p class="muted">{t("welcome.step1.text")}</p>
        {:else if step === 1}
          <h1>{t("welcome.step2.title")}</h1>
          {#if o?.platform === "windows"}
            {#if o.virtual_status === "ready"}
              <p class="status ok"><Icon name="check" size={20} /> {t("welcome.step2.ok")}</p>
            {:else}
              <p class="status bad"><Icon name="alert" size={20} /> {t("welcome.step2.missing")}</p>
              <div class="row">
                <button class="primary" onclick={() => api.installDriver("vigembus")}>{t("welcome.step2.install")}</button>
                <button onclick={refreshOverview}>{t("welcome.step2.recheck")}</button>
              </div>
            {/if}
            {#if o.hidhide_installed}
              <p class="status ok"><Icon name="check" size={20} /> {t("welcome.step2.double.ok")}</p>
            {:else}
              <p class="muted">{t("welcome.step2.double.missing")}</p>
              <div class="row">
                <button class="primary" onclick={() => api.installDriver("hidhide")}>{t("welcome.step2.double.install")}</button>
                <button onclick={refreshOverview}>{t("welcome.step2.recheck")}</button>
              </div>
            {/if}
          {:else}
            <p class="muted">{t("welcome.step2.macos")}</p>
          {/if}
        {:else if step === 2}
          <h1>{t("welcome.step3.title")}</h1>
          <ControllerMirror
            model={found?.model ?? "dual_sense"}
            input={found?.input ?? null}
            color={found ? playerColor(found) : "#6a6873"}
            light={found ? found.lightbar : "#2c2c35"}
            width={250}
          />
          {#if found}
            <p class="status ok"><Icon name="check" size={20} /> {t("welcome.step3.found", { name: found.model_name })}</p>
          {:else}
            <p class="muted waiting">{t("welcome.step3.waiting")}</p>
            <ol class="small">
              <li>{t("controllers.empty.ds5")}</li>
              <li>{t("controllers.empty.ds4")}</li>
              <li>{t("controllers.empty.switch")}</li>
            </ol>
          {/if}
        {:else if step === 3}
          <h1>{t("welcome.step4.title")}</h1>
          <ControllerMirror model="dual_sense" color={previewColor} light={previewColor} leds={0b00100} width={250} hud={false} />
          <p class="muted">{t("welcome.step4.text")}</p>
          <div class="choices">
            <button class="choice" class:active={slotColors} aria-pressed={slotColors} onclick={() => (slotColors = true)}>
              <span class="stripes" aria-hidden="true"></span>{t("welcome.step4.slot")}
            </button>
            <div class="choice custom" class:active={!slotColors}>
              <ColorInput value={color} onchange={(c) => { color = c; slotColors = false; }} />
            </div>
          </div>
        {:else}
          <ControllerMirror model="dual_sense" color={previewColor} light={previewColor} leds={0b00100} width={250} hud={false} />
          <h1>{t("welcome.step5.title")}</h1>
          <p class="muted">{t("welcome.step5.text")}</p>
        {/if}
      </div>
    {/key}

    <div class="footer">
      {#if step < STEPS - 1}
        <button class="ghost" onclick={skip}>{t("welcome.skip")}</button>
      {/if}
      <div class="spacer"></div>
      {#if step > 0}
        <button onclick={() => step--}>{t("welcome.back")}</button>
      {/if}
      {#if step < STEPS - 1}
        <button class="primary" onclick={() => step++}>{t("welcome.next")}</button>
      {:else}
        <button class="primary" onclick={finish}>{t("welcome.finish")}</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    background:
      radial-gradient(circle, rgba(242, 239, 230, 0.06) 1px, transparent 1.6px) 0 0 / 11px 11px,
      rgba(6, 6, 8, 0.96);
    backdrop-filter: blur(6px);
    animation: fade 0.3s ease-out;
  }
  /* Two volt slashes cross the screen behind the panel. */
  .backdrop {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  .band {
    position: absolute;
    top: -20%;
    bottom: -20%;
    left: 58%;
    width: 170px;
    background: var(--volt);
    opacity: 0.9;
    transform: skewX(var(--skew));
    animation: band 0.7s var(--ease-out) both;
  }
  .band.thin {
    left: calc(58% + 200px);
    width: 26px;
    opacity: 0.5;
    animation-delay: 0.08s;
  }
  .wizard {
    position: relative;
    isolation: isolate;
    width: min(660px, 92vw);
    min-height: 520px;
    max-height: 94vh;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding: 26px 34px 24px;
    background: var(--ink-1);
    border: 1px solid var(--line-2);
    border-top: 3px solid var(--volt);
    box-shadow:
      14px 14px 0 rgba(0, 0, 0, 0.55),
      var(--shadow);
    animation: rise 0.45s var(--ease-punch) both;
  }
  .step-num {
    position: absolute;
    right: -10px;
    bottom: -48px;
    z-index: -1;
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 300px;
    line-height: 1;
    color: transparent;
    -webkit-text-stroke: 2px rgba(217, 255, 61, 0.09);
    pointer-events: none;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 18px;
  }
  .brand {
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 20px;
    line-height: 1;
    text-transform: uppercase;
  }
  .brand b {
    font-weight: 900;
    color: var(--volt);
  }
  .progress {
    flex: 1;
    display: flex;
    gap: 6px;
  }
  .progress span {
    flex: 1;
    height: 7px;
    transform: skewX(var(--skew));
    background: var(--ink-3);
    transition:
      background 0.3s,
      box-shadow 0.3s;
  }
  .progress span.done {
    background: color-mix(in srgb, var(--volt) 55%, var(--ink-3));
  }
  .progress span.current {
    background: var(--volt);
    box-shadow: 0 0 12px var(--volt);
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-x: hidden;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 16px;
    animation: enter 0.45s var(--ease-out) both;
  }
  .body h1 {
    font-size: 54px;
  }
  .body p {
    max-width: 470px;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 9px;
    font-weight: 650;
  }
  .status.ok {
    color: var(--ok);
  }
  .status.bad {
    color: var(--hot);
  }
  .waiting {
    animation: blink 1.6s ease-in-out infinite;
  }
  ol {
    margin: 0;
    padding-left: 20px;
    text-align: left;
    color: var(--text-2);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .choices {
    display: flex;
    gap: 14px;
    flex-wrap: wrap;
    justify-content: center;
    align-items: stretch;
  }
  .choice {
    --b-bg: var(--ink-2);
    --b-bg-hover: var(--ink-3);
    --b-line: var(--line-2);
    position: relative;
    isolation: isolate;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 18px;
  }
  .choice.custom::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    background: var(--ink-2);
    border: 1px solid var(--line-2);
  }
  .choice.active {
    --b-line: var(--volt);
  }
  .choice.active::before {
    border-color: var(--volt);
    box-shadow: 0 0 22px -8px var(--volt);
  }
  .stripes {
    width: 34px;
    height: 24px;
    transform: skewX(var(--skew));
    background: linear-gradient(90deg, #0040ff 0 25%, #ff1010 25% 50%, #00dc3c 50% 75%, #ff28a0 75%);
  }
  .footer {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(24px) scale(0.97);
    }
  }
  @keyframes band {
    from {
      transform: translateX(120vw) skewX(var(--skew));
    }
  }
  @keyframes blink {
    50% {
      opacity: 0.4;
    }
  }
</style>
