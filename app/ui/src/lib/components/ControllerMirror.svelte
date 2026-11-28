<script lang="ts" module>
  import type { Model } from "../types";

  export type PadKind = "ps5" | "edge" | "ps4" | "pro";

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
  // The controller seen from above, drawn in line art. Everything pressed
  // lights up in the player color, sticks move, triggers fill and touchpad
  // fingers show: a live mirror of the controller in the player's hands.
  import { contrastText } from "../color";
  import type { InputView } from "../types";

  let {
    model = "dual_sense",
    input = null,
    color = "#d9ff3d",
    light,
    leds = 0,
    width = 360,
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
  } = $props();

  const uid = $props.id();
  const kind = $derived(padKind(model));
  const ps = $derived(kind !== "pro");
  const ink = $derived(contrastText(color));
  const glow = $derived(light ?? color);

  const has = (b: string) => input?.buttons.includes(b) ?? false;
  const off = (v: number | undefined) => (v === undefined ? 0 : ((v - 128) / 128) * 8);

  const BODY =
    "M200 46C236 46 262 42 292 44C322 46 346 54 360 70C374 88 380 112 386 140C392 168 400 196 394 216" +
    "C388 236 360 246 340 236C322 228 312 210 300 194C288 178 262 168 236 168L164 168" +
    "C138 168 112 178 100 194C88 210 78 228 60 236C40 246 12 236 6 216C0 196 8 168 14 140" +
    "C20 112 26 88 40 70C54 54 78 46 108 44C138 42 164 46 200 46Z";
  const L2 = "M59.5 12L119.5 12L116 28L56 28Z";
  const R2 = "M283.5 12L343.5 12L340 28L280 28Z";

  // Positions: the Pro Controller swaps the left stick and the D-pad.
  const dpad = $derived(ps ? { x: 82, y: 104 } : { x: 150, y: 148 });
  const lstick = $derived(ps ? { x: 150, y: 146 } : { x: 82, y: 104 });
  const rstick = $derived(ps ? { x: 250, y: 146 } : { x: 250, y: 148 });
  const face = { x: 318, y: 104 };

  // D-pad arms pointing at the center.
  function arms(cx: number, cy: number) {
    const w = 6.5;
    return {
      dpad_up: `${cx - w},${cy - 22} ${cx + w},${cy - 22} ${cx + w},${cy - 8} ${cx},${cy - 2} ${cx - w},${cy - 8}`,
      dpad_down: `${cx - w},${cy + 22} ${cx + w},${cy + 22} ${cx + w},${cy + 8} ${cx},${cy + 2} ${cx - w},${cy + 8}`,
      dpad_left: `${cx - 22},${cy - w} ${cx - 22},${cy + w} ${cx - 8},${cy + w} ${cx - 2},${cy} ${cx - 8},${cy - w}`,
      dpad_right: `${cx + 22},${cy - w} ${cx + 22},${cy + w} ${cx + 8},${cy + w} ${cx + 2},${cy} ${cx + 8},${cy - w}`,
    };
  }
  const dpadArms = $derived(Object.entries(arms(dpad.x, dpad.y)));

  // Face buttons by position; the Pro Controller labels them X A B Y.
  const FACE = [
    { b: "triangle", dx: 0, dy: -20, letter: "X" },
    { b: "circle", dx: 20, dy: 0, letter: "A" },
    { b: "cross", dx: 0, dy: 20, letter: "B" },
    { b: "square", dx: -20, dy: 0, letter: "Y" },
  ];

  const pad = $derived(
    kind === "ps4" ? { x: 150, y: 52, w: 100, h: 58, r: 9, th: 942 } : { x: 146, y: 52, w: 108, h: 66, r: 12, th: 1080 },
  );
  const fingers = $derived(
    ps && input ? input.touch.filter((f) => f.active).map((f) => ({ x: pad.x + (f.x / 1920) * pad.w, y: pad.y + (f.y / pad.th) * pad.h })) : [],
  );

  const l2 = $derived(((input?.l2 ?? 0) / 255) * 68);
  const r2 = $derived(((input?.r2 ?? 0) / 255) * 68);
  const proLit = $derived(Math.min(4, [0, 1, 2, 3, 4].filter((i) => leds & (1 << i)).length));
</script>

<div class="mirror" aria-hidden="true" style="width:{width}px;--pc:{color};--pc-ink:{ink};--glow:{glow}">
  <!-- The soft shadow under the controller is a still layer of its own. As a
       filter on the live drawing, it was blurred again for every stick move. -->
  <svg class="shadow" viewBox="0 0 400 250"><path d={BODY} /></svg>
  <svg class="pad" viewBox="0 0 400 250">
  <defs>
    <linearGradient id="{uid}-body" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#1e1e25" />
      <stop offset="1" stop-color="#111115" />
    </linearGradient>
    <clipPath id="{uid}-l2"><path d={L2} /></clipPath>
    <clipPath id="{uid}-r2"><path d={R2} /></clipPath>
  </defs>

  <!-- Triggers fill with the analog value. -->
  <path class="frame" d={L2} />
  {#if l2 > 0}<rect class="fill" clip-path="url(#{uid}-l2)" x="54" y="10" width={l2} height="20" />{/if}
  <text class="tl" x="47" y="23.5" text-anchor="end">L2</text>
  <path class="frame" d={R2} />
  {#if r2 > 0}<rect class="fill" clip-path="url(#{uid}-r2)" x={346 - r2} y="10" width={r2} height="20" />{/if}
  <text class="tl" x="353" y="23.5">R2</text>

  <path class="shoulder" class:on={has("l1")} d="M112 37C84 38 62 45 48 59" />
  <path class="shoulder" class:on={has("r1")} d="M288 37C316 38 338 45 352 59" />

  <path class="body" d={BODY} fill="url(#{uid}-body)" />

  {#if kind === "edge"}
    <rect class="part paddle" class:on={has("left_paddle")} x="58" y="196" width="9" height="22" rx="4.5" transform="rotate(-24 62.5 207)" />
    <rect class="part paddle" class:on={has("right_paddle")} x="333" y="196" width="9" height="22" rx="4.5" transform="rotate(24 337.5 207)" />
  {/if}

  {#if ps}
    <rect class="part" class:on={has("touchpad")} x={pad.x} y={pad.y} width={pad.w} height={pad.h} rx={pad.r} />
    {#each fingers as f, i (i)}
      <circle class="finger" cx={f.x} cy={f.y} r="4.5" />
    {/each}
    {#if kind === "ps4"}
      <path class="lightbar-base" d="M154 45L246 45" />
      <path class="lightbar" d="M154 45L246 45" />
      <rect class="part" class:on={has("share")} x="132" y="51" width="6" height="13" rx="3" transform="rotate(-12 135 57.5)" />
      <rect class="part" class:on={has("options")} x="262" y="51" width="6" height="13" rx="3" transform="rotate(12 265 57.5)" />
    {:else}
      <path class="lightbar-base" d="M139 60Q132 86 140 114M261 60Q268 86 260 114" />
      <path class="lightbar" d="M139 60Q132 86 140 114M261 60Q268 86 260 114" />
      <rect class="part" class:on={has("share")} x="127" y="50" width="6.5" height="14" rx="3.25" transform="rotate(-18 130 57)" />
      <rect class="part" class:on={has("options")} x="266.5" y="50" width="6.5" height="14" rx="3.25" transform="rotate(18 270 57)" />
      {#each [0, 1, 2, 3, 4] as i (i)}
        <circle class="led" class:on={leds & (1 << i)} cx={188 + i * 6} cy="126" r="1.8" />
      {/each}
      <rect class="part" class:on={has("mute")} x="193" y="151" width="14" height="5" rx="2.5" />
    {/if}
    <circle class="part" class:on={has("ps")} cx="200" cy="140" r="6.5" />
    {#if kind === "edge"}
      <rect class="part" class:on={has("left_fn")} x="176" y="160" width="10" height="4.5" rx="2.25" />
      <rect class="part" class:on={has("right_fn")} x="214" y="160" width="10" height="4.5" rx="2.25" />
    {/if}
  {:else}
    <g class="btn" class:on={has("share")}>
      <circle class="part" cx="160" cy="66" r="6.5" />
      <path class="glyph" d="M156.5 66L163.5 66" />
    </g>
    <g class="btn" class:on={has("options")}>
      <circle class="part" cx="240" cy="66" r="6.5" />
      <path class="glyph" d="M236.5 66L243.5 66M240 62.5L240 69.5" />
    </g>
    <rect class="part" class:on={has("touchpad")} x="157" y="93" width="11" height="11" rx="2.5" />
    <circle class="part" class:on={has("ps")} cx="233" cy="98.5" r="7" />
    <circle class="ring" cx="233" cy="98.5" r="3.5" />
    {#each [0, 1, 2, 3] as i (i)}
      <rect class="led" class:on={i < proLit} x={183 + i * 8} y="159" width="6" height="2.4" rx="1" />
    {/each}
  {/if}

  {#each dpadArms as [b, points] (b)}
    <polygon class="part" class:on={has(b)} {points} />
  {/each}

  {#each FACE as f (f.b)}
    {@const x = face.x + f.dx}
    {@const y = face.y + f.dy}
    <g class="btn" class:on={has(f.b)}>
      <circle class="part" cx={x} cy={y} r="9.5" />
      {#if !ps}
        <text class="letter" {x} {y}>{f.letter}</text>
      {:else if f.b === "triangle"}
        <path class="glyph" d="M{x} {y - 4.6}L{x + 4.6} {y + 3.4}L{x - 4.6} {y + 3.4}Z" />
      {:else if f.b === "circle"}
        <circle class="glyph" cx={x} cy={y} r="4.3" />
      {:else if f.b === "cross"}
        <path class="glyph" d="M{x - 3.6} {y - 3.6}L{x + 3.6} {y + 3.6}M{x + 3.6} {y - 3.6}L{x - 3.6} {y + 3.6}" />
      {:else}
        <rect class="glyph" x={x - 3.7} y={y - 3.7} width="7.4" height="7.4" />
      {/if}
    </g>
  {/each}

  {#each [{ s: lstick, b: "l3", x: input?.lx, y: input?.ly }, { s: rstick, b: "r3", x: input?.rx, y: input?.ry }] as st (st.b)}
    <g class="stick" class:on={has(st.b)}>
      <circle class="well" cx={st.s.x} cy={st.s.y} r="21" />
      <circle class="part cap" cx={st.s.x + off(st.x)} cy={st.s.y + off(st.y)} r="13" />
      <circle class="ring" cx={st.s.x + off(st.x)} cy={st.s.y + off(st.y)} r="7.5" />
    </g>
  {/each}
  </svg>
</div>

<style>
  .mirror {
    position: relative;
    display: block;
    max-width: 100%;
  }
  .shadow,
  .pad {
    display: block;
    width: 100%;
    height: auto;
    overflow: visible;
  }
  .shadow {
    position: absolute;
    inset: 0;
    transform: translateY(18px);
    filter: blur(11px);
    opacity: 0.55;
    /* Its own layer: drawn once, then only composited. */
    will-change: transform;
    pointer-events: none;
  }
  .shadow path {
    fill: #000;
  }
  .pad {
    position: relative;
  }
  .body {
    stroke: rgba(242, 239, 230, 0.5);
    stroke-width: 1.6;
  }
  .part {
    fill: #1b1b21;
    stroke: rgba(242, 239, 230, 0.34);
    stroke-width: 1.3;
    transition:
      fill 0.12s ease-out,
      stroke 0.12s ease-out;
  }
  /* Presses show at once; releases fade. */
  .part.on,
  .btn.on .part,
  .stick.on .cap {
    fill: var(--pc);
    stroke: var(--pc);
    filter: drop-shadow(0 0 5px var(--pc));
    transition: none;
  }
  .paddle {
    stroke-dasharray: 2.5 2.5;
  }
  .glyph {
    fill: none;
    stroke: rgba(242, 239, 230, 0.55);
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .btn.on .glyph {
    stroke: var(--pc-ink);
  }
  .letter {
    fill: rgba(242, 239, 230, 0.6);
    font: 700 9px var(--font-mono);
    text-anchor: middle;
    dominant-baseline: central;
  }
  .btn.on .letter {
    fill: var(--pc-ink);
  }
  .well {
    fill: #0b0b0e;
    stroke: rgba(242, 239, 230, 0.2);
    stroke-width: 1.2;
  }
  .ring {
    fill: none;
    stroke: rgba(242, 239, 230, 0.13);
    stroke-width: 1;
    pointer-events: none;
  }
  .stick.on .ring {
    stroke: color-mix(in srgb, var(--pc-ink) 35%, transparent);
  }
  .shoulder {
    fill: none;
    stroke: rgba(242, 239, 230, 0.2);
    stroke-width: 6;
    stroke-linecap: round;
    transition: stroke 0.12s ease-out;
  }
  .shoulder.on {
    stroke: var(--pc);
    filter: drop-shadow(0 0 5px var(--pc));
    transition: none;
  }
  .frame {
    fill: #111115;
    stroke: rgba(242, 239, 230, 0.28);
    stroke-width: 1.2;
  }
  .fill {
    fill: var(--pc);
  }
  .tl {
    fill: var(--text-3);
    font: 500 9px var(--font-mono);
  }
  .lightbar-base {
    fill: none;
    stroke: rgba(242, 239, 230, 0.1);
    stroke-width: 4;
    stroke-linecap: round;
  }
  .lightbar {
    fill: none;
    stroke: var(--glow);
    stroke-width: 3.5;
    stroke-linecap: round;
    filter: drop-shadow(0 0 4px var(--glow)) drop-shadow(0 0 10px var(--glow));
  }
  .finger {
    fill: var(--pc);
    filter: drop-shadow(0 0 6px var(--pc));
  }
  .led {
    fill: rgba(242, 239, 230, 0.16);
  }
  .led.on {
    fill: #fff;
    filter: drop-shadow(0 0 3px #fff);
  }
</style>
