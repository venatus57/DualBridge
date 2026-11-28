<script lang="ts" module>
  import type { PadKind } from "../controllerArt";
  import type { Model } from "../types";

  export type { PadKind };

  export function padKind(model: Model): PadKind {
    switch (model) {
      case "dual_shock4":
        return "ps4";
      case "dual_sense_edge":
        return "edge";
      case "switch_pro":
        return "pro";
      default:
        return "ps5";
    }
  }
</script>

<script lang="ts">
  // The controller in the player's hands: a photo of the real one, alive.
  // Everything pressed lights up in the player color, the sticks move, the
  // triggers fill, touchpad fingers show and the light bar takes the color
  // the controller really has.
  //
  // The photo (with its shadow) and the light bar are still pictures, and the
  // stick caps only move with a transform: playing costs almost nothing to
  // draw, and nothing is blurred or filtered while it runs.
  import { ART, ART_H, ART_TOP, ART_W, GAUGE_H, GAUGE_LEAN, GAUGE_W, PHOTO_PAD, type Box, type Pt, type Spot } from "../controllerArt";
  import { contrastText, fromHex } from "../color";
  import type { InputView } from "../types";

  let {
    model = "dual_sense",
    input = null,
    color = "#d9ff3d",
    light,
    leds = 0,
    width = 360,
    hud = true,
  }: {
    model?: Model;
    input?: InputView | null;
    /** Color of pressed buttons (the player color). */
    color?: string;
    /** Lightbar color; defaults to `color`. */
    light?: string;
    /** Player LEDs, bit 0 = leftmost. */
    leds?: number;
    width?: number;
    /** Trigger gauges and shoulder marks above the controller. Without them
     *  the view is just the controller, for places that only show it off. */
    hud?: boolean;
  } = $props();

  const uid = $props.id();
  const kind = $derived(padKind(model));
  const art = $derived(ART[kind]);
  const ps = $derived(kind !== "pro");
  const ink = $derived(contrastText(color));
  const glow = $derived(light ?? color);
  // The white core of the light bar fades with its brightness.
  const lit = $derived.by(() => {
    const c = fromHex(glow);
    return Math.max(c.r, c.g, c.b) / 255;
  });

  // Every controller sits in the same frame, centered under the gauges.
  const top = $derived(hud ? ART_TOP : 0);
  const height = $derived(ART_H - ART_TOP + top);
  const oy = $derived(top + (ART_H - ART_TOP - art.h) / 2);
  const pct = (v: number, of: number) => `${((v / of) * 100).toFixed(3)}%`;
  /** Places a layer over the frame, from a box in photo units. */
  const place = (b: Box) => `left:${pct(b[0], ART_W)};top:${pct(b[1] + oy, height)};width:${pct(b[2], ART_W)};height:${pct(b[3], height)}`;

  const has = (b: string) => input?.buttons.includes(b) ?? false;
  const push = (v: number | undefined) => (v === undefined ? 0 : ((v - 128) / 128) * art.travel);
  const lx = $derived(push(input?.lx));
  const ly = $derived(push(input?.ly));
  const rx = $derived(push(input?.rx));
  const ry = $derived(push(input?.ry));

  const fingers = $derived.by(() => {
    const pad = art.touchpad;
    if (!pad || !input) return [];
    const [tl, tr, br, bl] = pad.quad;
    const mix = (a: Pt, b: Pt, t: number): Pt => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    const unit = (v: number, range: number) => Math.min(1, Math.max(0, v / range));
    return input.touch
      .filter((f) => f.active)
      .map((f) => {
        const u = unit(f.x, 1920);
        return mix(mix(tl, tr, u), mix(bl, br, u), unit(f.y, pad.range));
      });
  });

  // Trigger gauges, leaning like the rest of the interface.
  const frame = ([x, y]: Pt) => `M${x} ${y}L${x + GAUGE_W} ${y}L${x + GAUGE_W - GAUGE_LEAN} ${y + GAUGE_H}L${x - GAUGE_LEAN} ${y + GAUGE_H}Z`;
  const l2 = $derived(((input?.l2 ?? 0) / 255) * (GAUGE_W + GAUGE_LEAN));
  const r2 = $derived(((input?.r2 ?? 0) / 255) * (GAUGE_W + GAUGE_LEAN));

  // The Pro Controller shows a player number as that many lights.
  const lights = $derived.by(() => {
    const n = art.leds.at.length;
    const on = (i: number) => (leds & (1 << i)) !== 0;
    if (ps) return art.leds.at.map((_, i) => on(i));
    const count = Math.min(n, [0, 1, 2, 3, 4].filter(on).length);
    return art.leds.at.map((_, i) => i < count);
  });

  const spots = $derived(kind === "edge" && art.edge ? [...art.spots, ...art.edge] : art.spots);
  const center = (s: Spot): Pt => s.at ?? (s.e ? [s.e[0], s.e[1]] : s.bar ? [s.bar[0], s.bar[1]] : [0, 0]);
</script>

{#snippet glyph(g: NonNullable<Spot["glyph"]>, x: number, y: number, k: number)}
  {#if g === "triangle"}
    <path class="glyph" d="M{x} {y - k}L{x + k * 0.98} {y + k * 0.7}L{x - k * 0.98} {y + k * 0.7}Z" />
  {:else if g === "circle"}
    <circle class="glyph" cx={x} cy={y} r={k * 0.9} />
  {:else if g === "cross"}
    <path class="glyph" d="M{x - k * 0.76} {y - k * 0.76}L{x + k * 0.76} {y + k * 0.76}M{x + k * 0.76} {y - k * 0.76}L{x - k * 0.76} {y + k * 0.76}" />
  {:else if g === "square"}
    <rect class="glyph" x={x - k * 0.8} y={y - k * 0.8} width={k * 1.6} height={k * 1.6} />
  {:else if g === "up"}
    <path class="glyph solid" d="M{x} {y - k * 0.6}L{x + k} {y + k * 0.6}L{x - k} {y + k * 0.6}Z" />
  {:else if g === "down"}
    <path class="glyph solid" d="M{x} {y + k * 0.6}L{x + k} {y - k * 0.6}L{x - k} {y - k * 0.6}Z" />
  {:else if g === "left"}
    <path class="glyph solid" d="M{x - k * 0.6} {y}L{x + k * 0.6} {y - k}L{x + k * 0.6} {y + k}Z" />
  {:else if g === "right"}
    <path class="glyph solid" d="M{x + k * 0.6} {y}L{x - k * 0.6} {y - k}L{x - k * 0.6} {y + k}Z" />
  {:else if g === "minus"}
    <path class="glyph" d="M{x - k} {y}L{x + k} {y}" />
  {:else if g === "plus"}
    <path class="glyph" d="M{x - k} {y}L{x + k} {y}M{x} {y - k}L{x} {y + k}" />
  {:else if g === "home"}
    <path class="glyph" d="M{x - k} {y}L{x} {y - k}L{x + k} {y}M{x - k * 0.62} {y - k * 0.1}L{x - k * 0.62} {y + k * 0.85}L{x + k * 0.62} {y + k * 0.85}L{x + k * 0.62} {y - k * 0.1}" />
  {:else if g === "capture"}
    <circle class="glyph solid" cx={x} cy={y} r={k * 0.62} />
  {:else}
    <text class="letter" {x} {y} font-size={k * 2.1}>{g}</text>
  {/if}
{/snippet}

<div class="mirror" aria-hidden="true" style="width:{width}px;aspect-ratio:{ART_W}/{height};--pc:{color};--pc-ink:{ink};--glow:{glow}">
  {#if art.backLight}
    <div class="back-light" style={place(art.backLight)}></div>
  {/if}
  <img
    src={art.photo}
    alt=""
    draggable="false"
    style={place([-PHOTO_PAD.x, -PHOTO_PAD.top, ART_W + 2 * PHOTO_PAD.x, art.h + PHOTO_PAD.top + PHOTO_PAD.bottom])}
  />
  {#if art.light}
    <div class="light" style="{place(art.light.box)};-webkit-mask-image:url({art.light.map});mask-image:url({art.light.map})"></div>
    <img class="core" src={art.light.core} alt="" draggable="false" style="{place(art.light.box)};opacity:{(lit * 0.5).toFixed(2)}" />
  {/if}

  <!-- The stick caps are pictures of their own, so they can move. -->
  <div class="cap" class:on={has("l3")} style="{place(art.sticks[0].box)};transform:translate({pct(lx, art.sticks[0].box[2])},{pct(ly, art.sticks[0].box[3])})">
    <img src={art.sticks[0].src} alt="" draggable="false" />
  </div>
  <div class="cap" class:on={has("r3")} style="{place(art.sticks[1].box)};transform:translate({pct(rx, art.sticks[1].box[2])},{pct(ry, art.sticks[1].box[3])})">
    <img src={art.sticks[1].src} alt="" draggable="false" />
  </div>

  <svg class="live" viewBox="0 0 {ART_W} {height}">
    {#if hud}
      <defs>
        <clipPath id="{uid}-l2"><path d={frame(art.l2)} /></clipPath>
        <clipPath id="{uid}-r2"><path d={frame(art.r2)} /></clipPath>
      </defs>
    {/if}
    <g transform="translate(0 {oy})">
      {#if hud}
        <!-- Triggers fill with the analog value. -->
        <path class="frame" d={frame(art.l2)} />
        {#if l2 > 0}<rect class="fill" clip-path="url(#{uid}-l2)" x={art.l2[0] - GAUGE_LEAN} y={art.l2[1]} width={l2} height={GAUGE_H} />{/if}
        <text class="tl" x={art.l2[0] - GAUGE_LEAN - 18} y={art.l2[1] + GAUGE_H - 13} text-anchor="end">{ps ? "L2" : "ZL"}</text>
        <path class="frame" d={frame(art.r2)} />
        {#if r2 > 0}<rect class="fill" clip-path="url(#{uid}-r2)" x={art.r2[0] + GAUGE_W - r2} y={art.r2[1]} width={r2} height={GAUGE_H} />{/if}
        <text class="tl" x={art.r2[0] + GAUGE_W + 18} y={art.r2[1] + GAUGE_H - 13}>{ps ? "R2" : "ZR"}</text>

        <path class="shoulder" class:on={has("l1")} d={art.l1} />
        <path class="shoulder" class:on={has("r1")} d={art.r1} />
      {/if}

      {#if art.touchpad}
        <path class="pad" class:on={has("touchpad")} d={art.touchpad.d} />
        {#each fingers as f, i (i)}
          <circle class="finger" cx={f[0]} cy={f[1]} r="24" />
        {/each}
      {/if}

      {#each art.leds.at as at, i (i)}
        {#if lights[i]}
          <ellipse class="led-halo" cx={at[0]} cy={at[1]} rx={art.leds.size[0] * 2} ry={art.leds.size[1] * 2.6} fill={art.leds.color} />
          <ellipse cx={at[0]} cy={at[1]} rx={art.leds.size[0]} ry={art.leds.size[1]} fill={art.leds.color} />
        {/if}
      {/each}

      {#each spots as s (s.b)}
        {@const at = center(s)}
        <g class="spot" class:on={has(s.b)} class:drawn={s.drawn}>
          {#if s.e}
            <ellipse class="hit" cx={s.e[0]} cy={s.e[1]} rx={s.e[2]} ry={s.e[3]} />
          {:else if s.bar}
            <rect
              class="hit"
              x={s.bar[0] - s.bar[2] / 2}
              y={s.bar[1] - s.bar[3] / 2}
              width={s.bar[2]}
              height={s.bar[3]}
              rx={Math.min(s.bar[2], s.bar[3]) / 2}
              transform="rotate({s.bar[4]} {s.bar[0]} {s.bar[1]})"
            />
          {:else}
            <path class="hit" d={s.d} />
          {/if}
          {#if s.glyph}
            {@render glyph(s.glyph, at[0], at[1], s.size ?? 26)}
          {/if}
        </g>
      {/each}
    </g>
  </svg>
</div>

<style>
  .mirror {
    position: relative;
    display: block;
    max-width: 100%;
    user-select: none;
  }
  .mirror > * {
    position: absolute;
    pointer-events: none;
  }
  .light {
    background: var(--glow);
    -webkit-mask-size: 100% 100%;
    mask-size: 100% 100%;
    -webkit-mask-repeat: no-repeat;
    mask-repeat: no-repeat;
  }
  .back-light {
    background: radial-gradient(ellipse at 50% 100%, var(--glow) 0%, color-mix(in srgb, var(--glow) 45%, transparent) 38%, transparent 72%);
  }
  .cap {
    will-change: transform;
  }
  .cap img {
    display: block;
    width: 100%;
    height: 100%;
  }
  /* A stick click tints its cap. */
  .cap::after {
    content: "";
    position: absolute;
    inset: 3%;
    border-radius: 50%;
    background: var(--pc);
    box-shadow: 0 0 10px var(--pc);
    opacity: 0;
    transition: opacity 0.14s ease-out;
  }
  .cap.on::after {
    opacity: 0.72;
    transition: none;
  }
  .live {
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }

  /* Presses show at once; releases fade. */
  .hit {
    fill: var(--pc);
    opacity: 0;
    transition: opacity 0.14s ease-out;
  }
  .spot.on .hit {
    opacity: 1;
    filter: drop-shadow(0 0 18px var(--pc));
    transition: none;
  }
  .spot.drawn .hit {
    fill: #17171c;
    stroke: rgba(242, 239, 230, 0.34);
    stroke-width: 5;
    stroke-dasharray: 11 10;
    opacity: 1;
  }
  .spot.drawn.on .hit {
    fill: var(--pc);
    stroke: var(--pc);
  }
  .glyph,
  .letter {
    opacity: 0;
  }
  .spot.on .glyph,
  .spot.on .letter {
    opacity: 1;
  }
  .glyph {
    fill: none;
    stroke: var(--pc-ink);
    stroke-width: 9;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .glyph.solid {
    fill: var(--pc-ink);
    stroke-width: 4;
  }
  .letter {
    fill: var(--pc-ink);
    font-family: var(--font-display);
    font-weight: 800;
    text-anchor: middle;
    dominant-baseline: central;
  }

  .pad {
    fill: var(--pc);
    fill-opacity: 0.3;
    stroke: var(--pc);
    stroke-width: 7;
    opacity: 0;
    transition: opacity 0.14s ease-out;
  }
  .pad.on {
    opacity: 1;
    transition: none;
  }
  .finger {
    fill: var(--pc);
    stroke: rgba(255, 255, 255, 0.85);
    stroke-width: 5;
  }
  .led-halo {
    opacity: 0.22;
  }

  .shoulder {
    fill: none;
    stroke: rgba(242, 239, 230, 0.17);
    stroke-width: 16;
    stroke-linecap: round;
    transition: stroke 0.14s ease-out;
  }
  .shoulder.on {
    stroke: var(--pc);
    filter: drop-shadow(0 0 20px var(--pc));
    transition: none;
  }
  .frame {
    fill: rgba(17, 17, 21, 0.9);
    stroke: rgba(242, 239, 230, 0.28);
    stroke-width: 5;
  }
  .fill {
    fill: var(--pc);
  }
  .tl {
    fill: var(--text-3);
    font: 500 36px var(--font-mono);
  }
</style>
