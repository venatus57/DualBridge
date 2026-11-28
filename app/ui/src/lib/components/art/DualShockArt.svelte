<svelte:options namespace="svg" />

<script lang="ts">
  // A DualShock 4 seen from above: black shell, light bar on the front edge,
  // colored face symbols, live buttons, sticks, triggers and touchpad.
  import type { InputView } from "../../types";
  import CommonDefs from "./CommonDefs.svelte";
  import { flipX, glowOf, mirrored, stickOffset } from "./geometry";
  import Stick from "./Stick.svelte";

  let { input, light }: { input: InputView | null; light: string } = $props();

  const id = $props.id();
  const has = (b: string) => input?.buttons.includes(b) ?? false;
  const glow = $derived(glowOf(light));

  const SHELL = mirrored(42, [
    [290, 42, 328, 38, 354, 40],
    [386, 42, 410, 52, 424, 68],
    [438, 84, 446, 104, 450, 126],
    [454, 150, 457, 176, 462, 200],
    [469, 230, 472, 262, 462, 284],
    [453, 304, 430, 312, 410, 305],
    [392, 298, 382, 284, 372, 268],
    [358, 244, 342, 226, 320, 218],
    [296, 210, 268, 208, 240, 208],
  ]);
  const PAD =
    "M188 47L292 47Q300 47 299.4 55L295 103Q294 113 284 113L196 113Q186 113 185 103L180.6 55Q180 47 188 47Z";
  const BAR = "M200 41.6C222 40.6 258 40.6 280 41.6";
  const R2 = "M332 41C360 29 395 29 419 45L413 54C391 42 361 42 337 49Z";
  const L2 = flipX(R2);
  const R1 = "M352 43C382 44 406 52 421 65";
  const L1 = flipX(R1);

  const DPAD = { x: 104, y: 118 };
  const FACE = { x: 376, y: 118 };
  const LS = { x: 184, y: 176 };
  const RS = { x: 296, y: 176 };

  // D-pad: a cross-shaped recess with four pointed keys.
  const W = 10;
  const OUT = 33;
  const KEY = `M${DPAD.x - W} ${DPAD.y - OUT + 4}Q${DPAD.x - W} ${DPAD.y - OUT} ${DPAD.x - W + 4} ${DPAD.y - OUT}L${DPAD.x + W - 4} ${DPAD.y - OUT}Q${DPAD.x + W} ${DPAD.y - OUT} ${DPAD.x + W} ${DPAD.y - OUT + 4}L${DPAD.x + W} ${DPAD.y - 15}L${DPAD.x} ${DPAD.y - 7}L${DPAD.x - W} ${DPAD.y - 15}Z`;
  const R = 13;
  const L = 37;
  const WELL = `M${DPAD.x - R} ${DPAD.y - L}H${DPAD.x + R}V${DPAD.y - R}H${DPAD.x + L}V${DPAD.y + R}H${DPAD.x + R}V${DPAD.y + L}H${DPAD.x - R}V${DPAD.y + R}H${DPAD.x - L}V${DPAD.y - R}H${DPAD.x - R}Z`;
  const KEYS = [
    { b: "dpad_up", r: 0 },
    { b: "dpad_right", r: 90 },
    { b: "dpad_down", r: 180 },
    { b: "dpad_left", r: 270 },
  ];

  const FACE_BTNS = [
    { b: "triangle", dx: 0, dy: -25, c: "#43d69e" },
    { b: "circle", dx: 25, dy: 0, c: "#ff5265" },
    { b: "cross", dx: 0, dy: 25, c: "#76a2ff" },
    { b: "square", dx: -25, dy: 0, c: "#f27fd8" },
  ];

  const GRILLE: [number, number][] = [];
  for (let r = -1; r <= 1; r++) {
    const n = r === 0 ? 9 : 7;
    for (let i = 0; i < n; i++) GRILLE.push([240 + (i - (n - 1) / 2) * 5, 134 + r * 4.6]);
  }

  const fingers = $derived(
    input
      ? input.touch
          .filter((t) => t.active)
          .map((t) => ({ x: 188 + (t.x / 1920) * 104, y: 51 + (t.y / 942) * 58 }))
      : [],
  );
  const l2 = $derived((input?.l2 ?? 0) / 255);
  const r2 = $derived((input?.r2 ?? 0) / 255);
</script>

<defs>
  <linearGradient id="{id}-shell" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#3d3f46" />
    <stop offset="0.45" stop-color="#25272c" />
    <stop offset="1" stop-color="#121316" />
  </linearGradient>
  <radialGradient id="{id}-sheen" cx="0.3" cy="0.16" r="0.6">
    <stop offset="0" stop-color="#fff" stop-opacity="0.22" />
    <stop offset="1" stop-color="#fff" stop-opacity="0" />
  </radialGradient>
  <linearGradient id="{id}-pad" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#2c2e34" />
    <stop offset="1" stop-color="#18191d" />
  </linearGradient>
  <clipPath id="{id}-clip"><path d={SHELL} /></clipPath>
  <clipPath id="{id}-l2"><path d={L2} /></clipPath>
  <clipPath id="{id}-r2"><path d={R2} /></clipPath>
</defs>
<CommonDefs {id} />

{#each [{ d: L2, v: l2, clip: "l2", x0: 148, x1: 61 }, { d: R2, v: r2, clip: "r2", x0: 332, x1: 419 }] as tr (tr.clip)}
  <path class="trigger" d={tr.d} fill="url(#{id}-trig)" />
  {#if tr.v > 0}
    <rect
      class="trigger-fill"
      clip-path="url(#{id}-{tr.clip})"
      x={Math.min(tr.x0, tr.x0 + (tr.x1 - tr.x0) * tr.v)}
      y="24"
      width={Math.abs(tr.x1 - tr.x0) * tr.v}
      height="34"
    />
  {/if}
{/each}

<g filter="url(#{id}-shadow)">
  <path d={SHELL} fill="url(#{id}-shell)" />
</g>
<g clip-path="url(#{id}-clip)">
  <path d={SHELL} fill="url(#{id}-sheen)" />
  <path d={SHELL} fill="none" stroke="#000" stroke-opacity="0.55" stroke-width="14" filter="url(#{id}-blur)" />
</g>
<path d={SHELL} fill="none" stroke="#5a5d66" stroke-opacity="0.7" stroke-width="1.1" />

<path class="bumper" class:on={has("l1")} d={L1} />
<path class="bumper" class:on={has("r1")} d={R1} />

<!-- Light bar on the front edge, seen from above, and its glow on the touchpad. -->
<path class="bar-base" d={BAR} />
{#if glow.alpha > 0.02}
  <g style="--lb:{glow.vivid}" opacity={glow.alpha}>
    <path class="bar-bloom" d={BAR} filter="url(#{id}-bloom)" />
    <path class="bar" d={BAR} />
  </g>
{/if}

<!-- Touchpad. -->
<path d={PAD} fill="#000" opacity="0.5" transform="translate(0 1.4)" filter="url(#{id}-soft)" />
<path d={PAD} fill="url(#{id}-pad)" stroke="#08090a" stroke-width="1" />
<path d="M190 49.5L290 49.5" stroke-width="1.6" stroke-linecap="round" stroke={glow.alpha > 0.02 ? glow.vivid : "#4a4d55"} stroke-opacity={glow.alpha > 0.02 ? 0.55 * glow.alpha : 0.5} />
{#if has("touchpad")}
  <path class="pad-press" d={PAD} />
{/if}
{#each fingers as p, i (i)}
  <circle class="finger" cx={p.x} cy={p.y} r="6" />
{/each}

<!-- Share and Options. -->
{#each [{ b: "share", x: 166, r: -18 }, { b: "options", x: 314, r: 18 }] as s (s.b)}
  <g transform="rotate({s.r} {s.x} 56)">
    <rect x={s.x - 3.2} y="49" width="6.4" height="14" rx="3.2" fill="#000" opacity="0.5" transform="translate(0 1)" />
    <rect class="key" fill="url(#{id}-btn)" class:on={has(s.b)} x={s.x - 3.2} y="49" width="6.4" height="14" rx="3.2" />
  </g>
{/each}

<!-- D-pad. -->
<path d={WELL} fill="#0c0d0f" stroke="#000" stroke-width="1" stroke-linejoin="round" />
{#each KEYS as k (k.b)}
  <g transform="rotate({k.r} {DPAD.x} {DPAD.y})">
    <path class="key" fill="url(#{id}-btn)" class:on={has(k.b)} d={KEY} />
    <path class="key-hi" d="M{DPAD.x - 6} {DPAD.y - 30.5}L{DPAD.x + 6} {DPAD.y - 30.5}" />
  </g>
{/each}

<!-- Face buttons with the colored symbols. -->
{#each FACE_BTNS as f (f.b)}
  {@const x = FACE.x + f.dx}
  {@const y = FACE.y + f.dy}
  <g class="face" class:on={has(f.b)} style="--sym:{f.c}">
    <circle cx={x} cy={y + 1.6} r="13" fill="#000" opacity="0.5" filter="url(#{id}-soft)" />
    <circle class="key" fill="url(#{id}-btn)" cx={x} cy={y} r="12.5" />
    <path class="key-hi" d="M{x - 8} {y - 7.6}A11.5 11.5 0 0 1 {x + 5.8} {y - 10.2}" />
    {#if f.b === "triangle"}
      <path class="sym" d="M{x} {y - 6}L{x + 5.8} {y + 4}L{x - 5.8} {y + 4}Z" />
    {:else if f.b === "circle"}
      <circle class="sym" cx={x} cy={y} r="5.4" />
    {:else if f.b === "cross"}
      <path class="sym" d="M{x - 4.8} {y - 4.8}L{x + 4.8} {y + 4.8}M{x + 4.8} {y - 4.8}L{x - 4.8} {y + 4.8}" />
    {:else}
      <rect class="sym" x={x - 4.8} y={y - 4.8} width="9.6" height="9.6" />
    {/if}
  </g>
{/each}

<!-- Speaker grille and PS button. -->
{#each GRILLE as [x, y], i (i)}
  <circle cx={x} cy={y} r="1.25" fill="#050506" />
  <circle cx={x} cy={y + 0.9} r="1" fill="#fff" opacity="0.06" />
{/each}
<circle cx="240" cy="183.5" r="9.5" fill="#000" opacity="0.5" filter="url(#{id}-soft)" />
<circle class="key" fill="url(#{id}-btn)" class:on={has("ps")} cx="240" cy="182" r="9" />
<path class="key-hi" d="M234 177A8 8 0 0 1 244 176" />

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
    stroke: #17181b;
    stroke-width: 6;
    stroke-linecap: round;
    transition: stroke 0.12s ease-out;
  }
  .bumper.on {
    stroke: var(--pc);
    filter: drop-shadow(0 0 5px var(--pc));
    transition: none;
  }
  .bar-base {
    fill: none;
    stroke: #2e3036;
    stroke-width: 3.6;
    stroke-linecap: round;
  }
  .bar {
    fill: none;
    stroke: var(--lb);
    stroke-width: 3.2;
    stroke-linecap: round;
  }
  .bar-bloom {
    fill: none;
    stroke: var(--lb);
    stroke-width: 10;
    stroke-linecap: round;
    opacity: 0.9;
  }
  .pad-press {
    fill: var(--pc);
    opacity: 0.3;
  }
  .finger {
    fill: var(--pc);
    stroke: #fff;
    stroke-width: 1.5;
    filter: drop-shadow(0 0 6px var(--pc));
  }
  .key {
    stroke: #050506;
    stroke-width: 0.8;
    transition:
      fill 0.12s ease-out,
      filter 0.12s ease-out;
  }
  .key.on,
  .face.on .key {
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
  .sym {
    fill: none;
    stroke: var(--sym);
    stroke-width: 1.9;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .face.on .sym {
    stroke: var(--pc-ink);
  }
</style>
