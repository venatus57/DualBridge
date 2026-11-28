<script lang="ts">
  import { api } from "../lib/api";
  import ColorInput from "../lib/components/ColorInput.svelte";
  import ControllerMirror from "../lib/components/ControllerMirror.svelte";
  import PageHeader from "../lib/components/PageHeader.svelte";
  import Segmented from "../lib/components/Segmented.svelte";
  import Slider from "../lib/components/Slider.svelte";
  import Toggle from "../lib/components/Toggle.svelte";
  import ProfilePicker from "../lib/components/ProfilePicker.svelte";
  import { hsv, toHex } from "../lib/color";
  import { SLOT_COLORS } from "../lib/defaults";
  import { t, type Key } from "../lib/i18n.svelte";
  import { ledPattern, playerColor, playerStyle } from "../lib/player";
  import {
    app,
    change,
    editedProfile,
    flushControllerLighting,
    flushProfile,
    saveControllerLightingSoon,
    saveProfileSoon,
  } from "../lib/store.svelte";
  import type { Brightness, Effect, EffectType, LightingConfig, MicLedMode, Rgb } from "../lib/types";

  // What is being edited: a profile's lighting, or one controller's own.
  const target = $derived(app.controllers.find((c) => c.identity === app.lightingTarget) ?? null);
  const own = $derived(target ? app.settings.controller_lighting[target.identity] : undefined);
  const profile = $derived(editedProfile());
  const lighting: LightingConfig = $derived(own ?? profile.lighting);
  const editing = $derived(!target || !!own);

  async function setTarget(identity: string) {
    await flushProfile();
    await flushControllerLighting();
    app.lightingTarget = identity || null;
  }

  function customize() {
    if (!target) return;
    const base = app.settings.profiles.find((p) => p.name === target.profile) ?? app.settings.profiles[0];
    const copy = JSON.parse(JSON.stringify(base.lighting)) as LightingConfig;
    // Keep showing the same color: the slot color becomes a fixed color.
    if (copy.effect.type === "slot_color") {
      copy.effect = { type: "static", color: SLOT_COLORS[(target.slot - 1) % SLOT_COLORS.length] };
    }
    change(api.setControllerLighting(target.identity, copy));
  }

  function resetToProfile() {
    if (target) change(api.setControllerLighting(target.identity, null));
  }

  const EFFECTS: EffectType[] = [
    "slot_color",
    "static",
    "breathing",
    "rainbow",
    "color_cycle",
    "strobe",
    "battery_level",
    "off",
  ];

  function save() {
    if (target) {
      if (own) saveControllerLightingSoon(target.identity, own);
    } else {
      saveProfileSoon(profile);
    }
  }

  function currentColor(): Rgb {
    const e = lighting.effect;
    if ("color" in e) return e.color;
    return SLOT_COLORS[0];
  }

  function pick(type: EffectType) {
    const color = currentColor();
    const effects: Record<EffectType, Effect> = {
      off: { type: "off" },
      slot_color: { type: "slot_color" },
      static: { type: "static", color },
      breathing: { type: "breathing", color, period_ms: 3000, min_level: 0.05 },
      rainbow: { type: "rainbow", period_ms: 6000, saturation: 1 },
      color_cycle: {
        type: "color_cycle",
        colors: [color, { r: 255, g: 40, b: 160 }, { r: 0, g: 220, b: 220 }],
        step_ms: 1500,
        smooth: true,
      },
      strobe: { type: "strobe", color, on_ms: 80, off_ms: 420 },
      battery_level: { type: "battery_level", empty: { r: 255, g: 0, b: 0 }, full: { r: 0, g: 220, b: 60 } },
    };
    lighting.effect = effects[type];
    save();
  }

  // Speed 1 (slow) to 10 (fast), mapped to a cycle duration.
  const toSpeed = (period: number, base: number) => Math.min(10, Math.max(1, Math.round(base / period)));
  const fromSpeed = (speed: number, base: number) => Math.round(base / speed);

  // Tile swatches; each one animates its effect on hover and while chosen.
  const rgb = (c: Rgb) => `rgb(${c.r},${c.g},${c.b})`;
  function swatch(type: EffectType): string {
    const c = toHex(currentColor());
    switch (type) {
      case "slot_color":
        return `linear-gradient(90deg, ${SLOT_COLORS.slice(0, 4).map((s, i) => `${rgb(s)} ${i * 25}% ${(i + 1) * 25}%`).join(",")})`;
      case "rainbow":
        return `linear-gradient(90deg, ${[0, 60, 120, 180, 240, 300, 360, 420, 480, 540, 600, 660, 720].map((h) => rgb(hsv(h, 1, 1))).join(",")})`;
      case "color_cycle":
        return `linear-gradient(90deg, ${c} 0 33.4%, #ff28a0 33.4% 66.7%, #00dcdc 66.7%)`;
      case "breathing":
        return `radial-gradient(closest-side, ${c}, transparent)`;
      case "battery_level":
        return "linear-gradient(90deg, #ff1010, #ffd200, #00dc3c)";
      case "strobe":
        return "repeating-linear-gradient(90deg, #ffffff 0 12px, transparent 12px 20px)";
      case "off":
        return "linear-gradient(to top right, transparent calc(50% - 1px), #6a6873 50%, transparent calc(50% + 1px))";
      default:
        return `linear-gradient(${c}, ${c})`;
    }
  }

  // Live preview: ask the backend to render a few seconds of the effect and
  // loop over the frames.
  const FPS = 30;
  let frames: string[] = $state(["#000000"]);
  let frame = $state(0);
  let previewBattery = $state(60);

  // A number, so the live controller updates (30 per second) don't restart
  // the preview.
  const previewSlot = $derived(target?.slot ?? 1);

  $effect(() => {
    const snapshot = $state.snapshot(lighting);
    const battery = previewBattery;
    const slot = previewSlot;
    const timer = setTimeout(async () => {
      frames = await api.previewLighting(snapshot, slot, battery, 12000, FPS);
    }, 60);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    let raf = 0;
    const start = performance.now();
    const loop = (now: number) => {
      frame = Math.floor(((now - start) / 1000) * FPS) % Math.max(1, frames.length);
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  });

  const previewColor = $derived(frames[frame] ?? "#000000");
  const previewLeds = $derived(ledPattern(lighting, previewSlot, previewBattery));

  const brightnessOptions = $derived(
    (["high", "medium", "low"] as Brightness[]).map((v) => ({ value: v, label: t(`brightness.${v}` as Key) })),
  );
  const micOptions = $derived(
    (["show_mute", "on", "pulse", "off"] as MicLedMode[]).map((v) => ({ value: v, label: t(`mic.${v}` as Key) })),
  );
  const ledOptions = $derived(
    (["slot_number", "battery", "custom", "off"] as const).map((v) => ({ value: v, label: t(`playerLeds.${v}` as Key) })),
  );
</script>

<section class="page">
  <PageHeader num={2} title={t("lighting.title")} subtitle={t("lighting.subtitle")}>
    {#if !target}<ProfilePicker />{/if}
  </PageHeader>

  {#if app.controllers.length > 0}
    <div class="targets" role="radiogroup" aria-label={t("lighting.target")}>
      <span class="tag">{t("lighting.target")}</span>
      <button class="target" role="radio" aria-checked={!target} class:active={!target} onclick={() => setTarget("")}>
        <span class="chip all"></span>{t("lighting.target.profile")}
      </button>
      {#each app.controllers as c (c.identity)}
        <button
          class="target"
          role="radio"
          aria-checked={target?.identity === c.identity}
          class:active={target?.identity === c.identity}
          style={playerStyle(c)}
          onclick={() => setTarget(c.identity)}
        >
          <span class="chip">P{c.slot}</span>{c.name}
        </button>
      {/each}
    </div>
  {/if}

  {#if target?.model === "switch_pro"}
    <div class="notice info">
      <p>{t("lighting.noLightbar")}</p>
    </div>
  {/if}

  {#if target && !own}
    <div class="notice">
      <p>{t("lighting.follows", { profile: target.profile })}</p>
      <div class="spacer"></div>
      <button class="primary" onclick={customize}>{t("lighting.customize")}</button>
    </div>
  {:else if target}
    <div class="notice info">
      <p>{t("lighting.custom")}</p>
      <div class="spacer"></div>
      <button onclick={resetToProfile}>{t("lighting.reset")}</button>
    </div>
  {/if}

  <div class="layout" class:disabled={!editing}>
    <div class="card preview" style="--p:{previewColor}">
      <div class="preview-top">
        <span class="tag">{t("lighting.preview")}</span>
        <span class="hex">{previewColor.toUpperCase()}</span>
      </div>
      <div class="stage">
        <div class="spill"></div>
        <ControllerMirror
          model={target?.model ?? "dual_sense"}
          input={target?.input ?? null}
          color={target ? playerColor(target) : "#d9ff3d"}
          light={previewColor}
          leds={previewLeds}
          width={300}
          hud={false}
        />
        <div class="floor"></div>
      </div>
      {#if lighting.effect.type === "battery_level" || lighting.low_battery.enabled || lighting.player_leds.type === "battery"}
        <Slider label={t("controller.battery")} bind:value={previewBattery} min={0} max={100} step={1} format={(v) => `${v} %`} />
      {/if}
    </div>

    <div class="stack">
      <div class="card stack">
        <h2>{t("lighting.effect")}</h2>
        <div class="tiles">
          {#each EFFECTS as type (type)}
            <button class="tile fx-{type}" class:active={lighting.effect.type === type} onclick={() => pick(type)}>
              <span class="sw" style="--sw:{swatch(type)}"></span>
              <span class="tile-name">{t(`effect.${type}` as Key)}</span>
              <span class="tile-desc">{t(`effect.${type}.desc` as Key)}</span>
            </button>
          {/each}
        </div>

        {#if lighting.effect.type !== "off" && lighting.effect.type !== "slot_color"}
          <div class="divider"></div>
        {/if}
        {#if lighting.effect.type === "static"}
          {@const e = lighting.effect}
          <ColorInput label={t("lighting.color")} value={e.color} onchange={(c) => { e.color = c; save(); }} />
        {:else if lighting.effect.type === "breathing"}
          {@const e = lighting.effect}
          <ColorInput label={t("lighting.color")} value={e.color} onchange={(c) => { e.color = c; save(); }} />
          <div class="params">
            <Slider label={t("lighting.speed")} value={toSpeed(e.period_ms, 12000)} min={1} max={10} step={1} left={t("lighting.slow")} right={t("lighting.fast")} onchange={(v) => { e.period_ms = fromSpeed(v, 12000); save(); }} />
            <Slider label={t("lighting.minLevel")} bind:value={e.min_level} min={0} max={0.9} step={0.05} format={(v) => `${Math.round(v * 100)} %`} onchange={save} />
          </div>
        {:else if lighting.effect.type === "rainbow"}
          {@const e = lighting.effect}
          <div class="params">
            <Slider label={t("lighting.speed")} value={toSpeed(e.period_ms, 20000)} min={1} max={10} step={1} left={t("lighting.slow")} right={t("lighting.fast")} onchange={(v) => { e.period_ms = fromSpeed(v, 20000); save(); }} />
            <Slider label={t("lighting.saturation")} bind:value={e.saturation} min={0.2} max={1} step={0.05} format={(v) => `${Math.round(v * 100)} %`} onchange={save} />
          </div>
        {:else if lighting.effect.type === "color_cycle"}
          {@const e = lighting.effect}
          <span class="label">{t("lighting.colors")}</span>
          <div class="cycle">
            {#each e.colors as c, i (i)}
              <div class="cycle-item">
                <ColorInput value={c} presets={false} onchange={(nc) => { e.colors[i] = nc; save(); }} />
                {#if e.colors.length > 2}
                  <button class="ghost icon" aria-label="remove" onclick={() => { e.colors.splice(i, 1); save(); }}>✕</button>
                {/if}
              </div>
            {/each}
            {#if e.colors.length < 8}
              <button onclick={() => { e.colors.push({ r: 255, g: 255, b: 255 }); save(); }}>+ {t("lighting.addColor")}</button>
            {/if}
          </div>
          <div class="params">
            <Slider label={t("lighting.speed")} value={toSpeed(e.step_ms, 8000)} min={1} max={10} step={1} left={t("lighting.slow")} right={t("lighting.fast")} onchange={(v) => { e.step_ms = fromSpeed(v, 8000); save(); }} />
            <Toggle label={t("lighting.smooth")} bind:checked={e.smooth} onchange={save} />
          </div>
        {:else if lighting.effect.type === "strobe"}
          {@const e = lighting.effect}
          <ColorInput label={t("lighting.color")} value={e.color} onchange={(c) => { e.color = c; save(); }} />
          <div class="params">
            <Slider label={t("lighting.onTime")} bind:value={e.on_ms} min={20} max={1000} step={10} format={(v) => `${v} ms`} onchange={save} />
            <Slider label={t("lighting.offTime")} bind:value={e.off_ms} min={20} max={2000} step={10} format={(v) => `${v} ms`} onchange={save} />
          </div>
        {:else if lighting.effect.type === "battery_level"}
          {@const e = lighting.effect}
          <div class="params">
            <ColorInput label={t("lighting.empty")} value={e.empty} presets={false} onchange={(c) => { e.empty = c; save(); }} />
            <ColorInput label={t("lighting.full")} value={e.full} presets={false} onchange={(c) => { e.full = c; save(); }} />
          </div>
        {/if}
      </div>

      <div class="card stack">
        <h2>{t("lighting.general")}</h2>
        <Slider label={t("lighting.brightness")} bind:value={lighting.brightness} min={0} max={1} step={0.01} format={(v) => `${Math.round(v * 100)} %`} onchange={save} />
        <Toggle label={t("lighting.lowBattery")} bind:checked={lighting.low_battery.enabled} onchange={save} />
        {#if lighting.low_battery.enabled}
          <div class="params indent">
            <Slider label={t("lighting.lowBattery.threshold")} bind:value={lighting.low_battery.threshold} min={5} max={50} step={5} format={(v) => `${v} %`} onchange={save} />
            <ColorInput label={t("lighting.lowBattery.color")} value={lighting.low_battery.color} presets={false} onchange={(c) => { lighting.low_battery.color = c; save(); }} />
          </div>
        {/if}
        <Toggle label={t("lighting.charging")} bind:checked={lighting.charging_indicator} onchange={save} />
        <Toggle label={t("lighting.wave")} bind:checked={lighting.offset_by_slot} onchange={save} />
      </div>

      <div class="card stack">
        <h2>{t("lighting.dualsense")}</h2>
        <div class="field">
          <span class="label">{t("lighting.playerLeds")}</span>
          <Segmented
            options={ledOptions}
            value={lighting.player_leds.type}
            onchange={(v) => {
              lighting.player_leds = v === "custom" ? { type: "custom", pattern: 0b10101 } : { type: v };
              save();
            }}
          />
          {#if lighting.player_leds.type === "custom"}
            {@const m = lighting.player_leds}
            <div class="leds">
              {#each [0, 1, 2, 3, 4] as i (i)}
                <button
                  class="led"
                  class:on={m.pattern & (1 << i)}
                  aria-label="LED {i + 1}"
                  aria-pressed={!!(m.pattern & (1 << i))}
                  onclick={() => { m.pattern ^= 1 << i; save(); }}
                ></button>
              {/each}
            </div>
          {/if}
        </div>
        <div class="field">
          <span class="label">{t("lighting.playerLedBrightness")}</span>
          <Segmented options={brightnessOptions} value={lighting.player_led_brightness} onchange={(v) => { lighting.player_led_brightness = v; save(); }} />
        </div>
        <div class="field">
          <span class="label">{t("lighting.micLed")}</span>
          <Segmented options={micOptions} value={lighting.mic_led} onchange={(v) => { lighting.mic_led = v; save(); }} />
        </div>
      </div>
    </div>
  </div>
</section>

<style>
  /* Who the lighting applies to. */
  .targets {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .targets .tag {
    margin-right: 8px;
  }
  .target {
    --b-bg: var(--ink-2);
    --b-bg-hover: var(--ink-3);
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 5px 15px 5px 6px;
    color: var(--text-2);
  }
  .target.active {
    --b-bg: var(--ink-3);
    --b-line: var(--pc);
    color: var(--text);
  }
  .target.active::before {
    box-shadow: 0 0 22px -8px var(--pc);
  }
  .chip {
    position: relative;
    isolation: isolate;
    min-width: 30px;
    padding: 3px 7px 2px;
    text-align: center;
    color: var(--pc-ink);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 15px;
    line-height: 1;
  }
  .chip::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    background: var(--pc);
  }
  .chip.all {
    height: 20px;
  }
  .chip.all::before {
    background: repeating-linear-gradient(102deg, var(--volt) 0 4px, var(--ink-4) 4px 8px);
  }

  .notice {
    --n: var(--warn);
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 14px;
    padding: 12px 18px 12px 0;
    background: linear-gradient(90deg, color-mix(in srgb, var(--n) 11%, transparent), transparent 75%);
  }
  .notice::before {
    content: "";
    align-self: stretch;
    width: 6px;
    margin: -12px 4px -12px 0;
    background: var(--n);
  }
  .notice.info {
    --n: var(--volt);
  }

  .layout {
    display: grid;
    grid-template-columns: 340px 1fr;
    gap: 18px;
    align-items: start;
  }
  .layout.disabled {
    opacity: 0.4;
    filter: saturate(0.4);
    pointer-events: none;
  }

  /* Preview stage. */
  .preview {
    position: sticky;
    top: calc(var(--sticky-top, 0px) + 16px);
    display: flex;
    flex-direction: column;
    gap: 14px;
    overflow: hidden;
    padding: 16px 18px;
    background: #070708;
    border-color: color-mix(in srgb, var(--p) 22%, var(--line));
  }
  .preview-top {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  .hex {
    font-family: var(--font-mono);
    font-stretch: 85%;
    font-size: 12px;
    color: var(--p);
    text-shadow: 0 0 10px var(--p);
  }
  .stage {
    position: relative;
    height: 250px;
    display: grid;
    /* A definite column, so the controller shrinks with a narrow card. */
    grid-template-columns: minmax(0, 1fr);
    place-items: center;
    margin: 0 -18px;
  }
  .spill {
    position: absolute;
    top: -30px;
    left: 8%;
    right: 8%;
    height: 180px;
    background: radial-gradient(closest-side, var(--p), transparent);
    opacity: 0.32;
  }
  .stage :global(.mirror) {
    position: relative;
    max-width: calc(100% - 28px);
  }
  .floor {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    height: 74px;
    background:
      radial-gradient(60% 100% at 50% 0%, color-mix(in srgb, var(--p) 40%, transparent), transparent 70%),
      repeating-linear-gradient(102deg, rgba(242, 239, 230, 0.06) 0 1px, transparent 1px 22px);
    mask-image: linear-gradient(180deg, #000, transparent);
    transform: perspective(200px) rotateX(35deg);
    transform-origin: top;
  }

  /* Effect tiles. */
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 10px;
  }
  .tile {
    --b-bg: var(--ink-2);
    --b-bg-hover: var(--ink-3);
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    padding: 12px 12px 12px;
    text-align: left;
  }
  .tile::before {
    transform: none;
  }
  .tile.active {
    --b-bg: color-mix(in srgb, var(--volt) 8%, var(--ink-2));
    --b-bg-hover: color-mix(in srgb, var(--volt) 12%, var(--ink-2));
    --b-line: var(--volt);
  }
  .tile.active::after {
    content: "";
    position: absolute;
    top: -1px;
    right: -1px;
    border-style: solid;
    border-width: 0 18px 18px 0;
    border-color: transparent var(--volt) transparent transparent;
  }
  .sw {
    align-self: stretch;
    height: 34px;
    margin: 0 4px 9px;
    transform: skewX(var(--skew));
    background: var(--sw), #121216;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.06);
  }
  .tile-name {
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 850;
    font-stretch: 68%;
    font-size: 17px;
    line-height: 1;
    text-transform: uppercase;
  }
  .tile-desc {
    font-size: 12px;
    line-height: 1.35;
    color: var(--text-2);
  }
  /* Each swatch plays its effect on hover and while chosen. */
  .fx-breathing .sw {
    animation: breathe 2.6s ease-in-out infinite paused;
  }
  .fx-rainbow .sw {
    background-size: 200% 100%;
    animation: slide 3s linear infinite paused;
  }
  .fx-color_cycle .sw {
    animation: cycle 2.4s steps(3, jump-none) infinite paused;
  }
  .tile:hover.fx-color_cycle .sw,
  .tile.active.fx-color_cycle .sw {
    background-size: 300% 100%;
  }
  .fx-strobe .sw {
    animation: strobe 0.7s steps(1) infinite paused;
  }
  .fx-battery_level .sw {
    background:
      var(--sw) no-repeat,
      #121216;
    background-size: 30% 100%;
    animation: charge 2.6s var(--ease-out) infinite paused;
  }
  .tile:hover .sw,
  .tile.active .sw {
    animation-play-state: running;
  }
  @keyframes breathe {
    50% {
      opacity: 0.12;
    }
  }
  @keyframes slide {
    to {
      background-position: -200% 0;
    }
  }
  @keyframes cycle {
    to {
      background-position: 100% 0;
    }
  }
  @keyframes strobe {
    50% {
      opacity: 0.08;
    }
  }
  @keyframes charge {
    to {
      background-size: 100% 100%;
    }
  }

  .params {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
    align-items: start;
  }
  .indent {
    padding-left: 16px;
    border-left: 1px dashed var(--line-2);
  }
  .cycle {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
  .cycle-item {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .leds {
    display: flex;
    gap: 10px;
    padding: 6px 4px;
  }
  .led {
    --b-bg: var(--ink-3);
    --b-bg-hover: var(--ink-4);
    width: 30px;
    height: 12px;
    padding: 0;
  }
  .led.on {
    --b-bg: #fff;
    --b-bg-hover: #fff;
  }
  .led.on::before {
    box-shadow: 0 0 12px rgba(255, 255, 255, 0.8);
  }
  /* Smaller windows keep the preview next to the settings, just narrower,
     so the effect of a change stays in view. */
  @media (max-width: 1000px) {
    .layout {
      grid-template-columns: 250px 1fr;
      gap: 14px;
    }
    .stage {
      height: 190px;
    }
  }
  @media (max-width: 760px) {
    .layout {
      grid-template-columns: 1fr;
    }
    .preview {
      position: static;
    }
  }
</style>
