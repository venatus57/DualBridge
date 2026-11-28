<svelte:options namespace="svg" />

<script lang="ts">
  // A Switch Pro Controller seen from above: charcoal face, smoky grips,
  // offset sticks, A/B/X/Y letters and the four green player LEDs on top.
  import type { InputView } from "../../types";
  import CommonDefs from "./CommonDefs.svelte";
  import { flipX, mirrored, stickOffset } from "./geometry";
  import Stick from "./Stick.svelte";

  let { input, leds }: { input: InputView | null; leds: number } = $props();

  const id = $props.id();
  const has = (b: string) => input?.buttons.includes(b) ?? false;

  const SHELL = mirrored(46, [
    [288, 46, 328, 42, 358, 44],
    [392, 46, 418, 58, 433, 76],
    [447, 94, 453, 116, 457, 140],
    [461, 166, 465, 196, 466, 224],
    [467, 256, 459, 284, 441, 300],
    [424, 314, 401, 314, 386, 302],
    [373, 292, 365, 276, 356, 260],
    [345, 241, 327, 228, 302, 222],
    [282, 218, 262, 216, 240, 216],
  ]);
  // The smoky translucent grips cover the lower outer parts.
  const GRIP_R = "M480 132C440 134 398 146 376 174C362 192 356 220 352 262L352 330L480 330Z";
  const GRIP_EDGE = "M480 132C440 134 398 146 376 174C362 192 356 220 352 262";
  const GRIP_L = flipX(GRIP_R);
  const R2 = "M334 45C362 33 398 33 424 51L417 60C395 47 364 46 339 53Z";
  const L2 = flipX(R2);
  const R1 = "M354 47C386 48 412 59 428 75";
  const L1 = flipX(R1);

  const LS = { x: 114, y: 118 };
  const RS = { x: 296, y: 186 };
  const DPAD = { x: 184, y: 186 };
  const FACE = { x: 366, y: 118 };

  // D-pad: one cross-shaped piece; each arm lights up on its own.
  const A = 9.5;
  const LEN = 25;
  const CROSS = (() => {
    const { x, y } = DPAD;
    const r = 3;
    return [
      `M${x - A} ${y - LEN + r}Q${x - A} ${y - LEN} ${x - A + r} ${y - LEN}H${x + A - r}Q${x + A} ${y - LEN} ${x + A} ${y - LEN + r}`,
      `V${y - A}H${x + LEN - r}Q${x + LEN} ${y - A} ${x + LEN} ${y - A + r}V${y + A - r}Q${x + LEN} ${y + A} ${x + LEN - r} ${y + A}`,
      `H${x + A}V${y + LEN - r}Q${x + A} ${y + LEN} ${x + A - r} ${y + LEN}H${x - A + r}Q${x - A} ${y + LEN} ${x - A} ${y + LEN - r}`,
      `V${y + A}H${x - LEN + r}Q${x - LEN} ${y + A} ${x - LEN} ${y + A - r}V${y - A + r}Q${x - LEN} ${y - A} ${x - LEN + r} ${y - A}H${x - A}Z`,
    ].join("");
  })();
  const ARMS = [
    { b: "dpad_up", x: DPAD.x - A, y: DPAD.y - LEN, w: 2 * A, h: LEN - 4 },
    { b: "dpad_down", x: DPAD.x - A, y: DPAD.y + 4, w: 2 * A, h: LEN - 4 },
    { b: "dpad_left", x: DPAD.x - LEN, y: DPAD.y - A, w: LEN - 4, h: 2 * A },
    { b: "dpad_right", x: DPAD.x + 4, y: DPAD.y - A, w: LEN - 4, h: 2 * A },
  ];
  // Small arrows near the end of each arm.
  const ARROWS = [0, 90, 180, 270];

  // Face buttons by position, as the Switch labels them.
  const FACE_BTNS = [
    { b: "triangle", dx: 0, dy: -25, l: "X" },
    { b: "circle", dx: 25, dy: 0, l: "A" },
    { b: "cross", dx: 0, dy: 25, l: "B" },
    { b: "square", dx: -25, dy: 0, l: "Y" },
  ];

  // Switch numbering: as many LEDs as the pattern has lights (see switch.rs).
  const lit = $derived(Math.min(4, [0, 1, 2, 3, 4].filter((i) => leds & (1 << i)).length));
  const l2 = $derived((input?.l2 ?? 0) / 255);
  const r2 = $derived((input?.r2 ?? 0) / 255);
</script>

<defs>
  <linearGradient id="{id}-shell" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#3a3b41" />
    <stop offset="0.5" stop-color="#2a2b30" />
    <stop offset="1" stop-color="#18191c" />
  </linearGradient>
  <radialGradient id="{id}-sheen" cx="0.3" cy="0.16" r="0.6">
    <stop offset="0" stop-color="#fff" stop-opacity="0.18" />
    <stop offset="1" stop-color="#fff" stop-opacity="0" />
  </radialGradient>
  <linearGradient id="{id}-grip" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#0d0e10" stop-opacity="0.35" />
    <stop offset="0.4" stop-color="#0d0e10" stop-opacity="0.75" />
    <stop offset="1" stop-color="#050506" stop-opacity="0.9" />
  </linearGradient>
  <clipPath id="{id}-clip"><path d={SHELL} /></clipPath>
  <clipPath id="{id}-l2"><path d={L2} /></clipPath>
  <clipPath id="{id}-r2"><path d={R2} /></clipPath>
  <clipPath id="{id}-dpad"><path d={CROSS} /></clipPath>
</defs>
<CommonDefs {id} />

{#each [{ d: L2, v: l2, clip: "l2", x0: 146, x1: 56 }, { d: R2, v: r2, clip: "r2", x0: 334, x1: 424 }] as tr (tr.clip)}
  <path class="trigger" d={tr.d} fill="url(#{id}-trig)" />
  {#if tr.v > 0}
    <rect
      class="trigger-fill"
      clip-path="url(#{id}-{tr.clip})"
      x={Math.min(tr.x0, tr.x0 + (tr.x1 - tr.x0) * tr.v)}
      y="28"
      width={Math.abs(tr.x1 - tr.x0) * tr.v}
      height="36"
    />
  {/if}
{/each}

<g filter="url(#{id}-shadow)">
  <path d={SHELL} fill="url(#{id}-shell)" />
</g>
<g clip-path="url(#{id}-clip)">
  <path d={SHELL} fill="url(#{id}-sheen)" />
  <!-- Smoky grips with a glossy edge. -->
  <path d={GRIP_L} fill="url(#{id}-grip)" />
  <path d={GRIP_R} fill="url(#{id}-grip)" />
  <path d={GRIP_EDGE} fill="none" stroke="#fff" stroke-opacity="0.1" stroke-width="1.2" />
  <path d={flipX(GRIP_EDGE)} fill="none" stroke="#fff" stroke-opacity="0.1" stroke-width="1.2" />
  <path d={SHELL} fill="none" stroke="#000" stroke-opacity="0.55" stroke-width="14" filter="url(#{id}-blur)" />
</g>
<path d={SHELL} fill="none" stroke="#5c5f68" stroke-opacity="0.7" stroke-width="1.1" />

<path class="bumper" class:on={has("l1")} d={L1} />
<path class="bumper" class:on={has("r1")} d={R1} />

<!-- Player LEDs on the top edge. -->
{#each [0, 1, 2, 3] as i (i)}
  <rect class="led" class:on={i < lit} x={225 + i * 8.5} y="49" width="5.5" height="2.6" rx="1.2" />
{/each}

<!-- Minus, plus, capture and home. -->
<g class="small" class:on={has("share")}>
  <circle cx="198" cy="76" r="7.5" fill="#000" opacity="0.5" transform="translate(0 1)" />
  <circle class="key" fill="url(#{id}-btn)" cx="198" cy="76" r="7" />
  <path class="mark" d="M194 76H202" />
</g>
<g class="small" class:on={has("options")}>
  <circle cx="282" cy="76" r="7.5" fill="#000" opacity="0.5" transform="translate(0 1)" />
  <circle class="key" fill="url(#{id}-btn)" cx="282" cy="76" r="7" />
  <path class="mark" d="M278 76H286M282 72V80" />
</g>
<g class="small" class:on={has("touchpad")}>
  <rect x="205" y="104" width="14" height="14" rx="3" fill="#000" opacity="0.5" transform="translate(0 1)" />
  <rect class="key" fill="url(#{id}-btn)" x="205" y="104" width="14" height="14" rx="3" />
  <circle class="mark" cx="212" cy="111" r="3.4" />
</g>
<g class="small" class:on={has("ps")}>
  <circle cx="268" cy="111" r="10.5" fill="#000" opacity="0.5" transform="translate(0 1)" />
  <circle class="key" fill="url(#{id}-btn)" cx="268" cy="111" r="10" />
  <circle cx="268" cy="111" r="10" fill="none" stroke="#8d929c" stroke-opacity="0.55" stroke-width="1.4" />
  <path class="mark" d="M263.5 112.5L268 108.2L272.5 112.5M264.8 111.4V115.2H271.2V111.4" />
</g>

<!-- D-pad. -->
<path d={CROSS} fill="#000" opacity="0.5" transform="translate(0 2)" filter="url(#{id}-soft)" />
<path d={CROSS} fill="url(#{id}-btn)" stroke="#050506" stroke-width="0.8" />
<g clip-path="url(#{id}-dpad)">
  {#each ARMS as a (a.b)}
    <rect class="arm" class:on={has(a.b)} x={a.x} y={a.y} width={a.w} height={a.h} />
  {/each}
</g>
{#each ARROWS as r (r)}
  <path class="arrow" transform="rotate({r} {DPAD.x} {DPAD.y})" d="M{DPAD.x} {DPAD.y - 20}L{DPAD.x + 3.6} {DPAD.y - 15}H{DPAD.x - 3.6}Z" />
{/each}
<circle cx={DPAD.x} cy={DPAD.y} r="4" fill="#000" opacity="0.35" />

<!-- Face buttons. -->
{#each FACE_BTNS as f (f.b)}
  {@const x = FACE.x + f.dx}
  {@const y = FACE.y + f.dy}
  <g class="face" class:on={has(f.b)}>
    <circle cx={x} cy={y + 1.6} r="13" fill="#000" opacity="0.5" filter="url(#{id}-soft)" />
    <circle class="key" fill="url(#{id}-btn)" cx={x} cy={y} r="12.5" />
    <path class="key-hi" d="M{x - 8} {y - 7.6}A11.5 11.5 0 0 1 {x + 5.8} {y - 10.2}" />
    <text class="letter" {x} y={y + 0.5}>{f.l}</text>
  </g>
{/each}

{#each [{ s: LS, b: "l3", x: input?.lx, y: input?.ly }, { s: RS, b: "r3", x: input?.rx, y: input?.ry }] as st (st.b)}
  <Stick {id} x={st.s.x} y={st.s.y} dx={stickOffset(st.x, 6.5)} dy={stickOffset(st.y, 6.5)} on={has(st.b)} cap={23} well={31} />
{/each}

<style>
  .trigger {
    stroke: #0b0c0e;
    stroke-width: 1;
  }
  .trigger-fill {
    fill: var(--pc);
    opacity: 0.9;
  }
  .bumper {
    fill: none;
    stroke: #141517;
    stroke-width: 6;
    stroke-linecap: round;
    transition: stroke 0.12s ease-out;
  }
  .bumper.on {
    stroke: var(--pc);
    filter: drop-shadow(0 0 5px var(--pc));
    transition: none;
  }
  .led {
    fill: #1b1c1f;
  }
  .led.on {
    fill: #7dff9b;
    filter: drop-shadow(0 0 3px #4dff7a);
  }
  .key {
    stroke: #050506;
    stroke-width: 0.8;
    transition:
      fill 0.12s ease-out,
      filter 0.12s ease-out;
  }
  .face.on .key,
  .small.on .key {
    fill: var(--pc);
    filter: drop-shadow(0 0 6px var(--pc));
    transition: none;
  }
  .key-hi {
    fill: none;
    stroke: #fff;
    stroke-opacity: 0.2;
    stroke-width: 1.2;
    stroke-linecap: round;
  }
  .mark {
    fill: none;
    stroke: #c3c7cf;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .small.on .mark {
    stroke: var(--pc-ink);
  }
  .arm {
    fill: var(--pc);
    opacity: 0;
    transition: opacity 0.12s ease-out;
  }
  .arm.on {
    opacity: 1;
    transition: none;
  }
  .arrow {
    fill: #6f737c;
    pointer-events: none;
  }
  .letter {
    fill: #d0d3da;
    font: 700 11px var(--font-body);
    text-anchor: middle;
    dominant-baseline: central;
  }
  .face.on .letter {
    fill: var(--pc-ink);
  }
</style>
