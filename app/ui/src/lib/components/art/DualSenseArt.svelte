<svelte:options namespace="svg" />

<script lang="ts">
  // A DualSense (or DualSense Edge) seen from above: white shell, black core,
  // live buttons, sticks, triggers, touchpad, light bars and player LEDs.
  import type { InputView } from "../../types";
  import CommonDefs from "./CommonDefs.svelte";
  import { flipX, glowOf, mirrored, stickOffset } from "./geometry";
  import Stick from "./Stick.svelte";

  let {
    input,
    leds,
    light,
    edge = false,
  }: { input: InputView | null; leds: number; light: string; edge?: boolean } = $props();

  const id = $props.id();
  const has = (b: string) => input?.buttons.includes(b) ?? false;
  const glow = $derived(glowOf(light));

  // Outline: right half from the top center, mirrored.
  const SHELL = mirrored(33, [
    [285, 33, 322, 30, 352, 31],
    [386, 32, 410, 40, 426, 55],
    [441, 69, 450, 90, 455, 114],
    [460, 140, 463, 170, 466, 200],
    [469, 232, 470, 262, 463, 287],
    [456, 309, 433, 319, 409, 315],
    [391, 312, 379, 300, 369, 284],
    [357, 264, 344, 244, 327, 231],
    [305, 216, 274, 212, 240, 212],
  ]);
  // The black core around the sticks, clipped to the outline.
  const CORE = mirrored(121, [
    [282, 121, 318, 122, 337, 129],
    [357, 137, 367, 153, 369, 173],
    [371, 197, 362, 215, 350, 227],
    [340, 238, 336, 262, 336, 330],
    [300, 330, 270, 330, 240, 330],
  ]);
  const PAD =
    "M176 37L304 37Q312 37 311 45L305.2 104Q304 117 291 117L189 117Q176 117 174.8 104L169 45Q168 37 176 37Z";
  const BAR_R = "M318 45L312.2 104Q311 119 298 122";
  const BAR_L = flipX(BAR_R);
  const R2 = "M328 32C356 21 392 20 417 35L412 45C389 33 358 33 333 41Z";
  const L2 = flipX(R2);
  const R1 = "M346 34C378 34 404 40 421 53";
  const L1 = flipX(R1);

  const DPAD = { x: 104, y: 112 };
  const FACE = { x: 376, y: 112 };
  const LS = { x: 180, y: 177 };
  const RS = { x: 300, y: 177 };

  // D-pad keys: rounded arms with a point towards the center.
  function key(dir: "up" | "down" | "left" | "right"): string {
    const { x, y } = DPAD;
    const w = 11;
    const out = 37;
    const inn = 17;
    const tip = 9;
    // Built pointing up, then rotated.
    const pts = `M${x - w} ${y - out + 4}Q${x - w} ${y - out} ${x - w + 4} ${y - out}L${x + w - 4} ${y - out}Q${x + w} ${y - out} ${x + w} ${y - out + 4}L${x + w} ${y - inn}L${x} ${y - tip}L${x - w} ${y - inn}Z`;
    return pts;
  }
  const ROT = { up: 0, right: 90, down: 180, left: 270 } as const;
  const KEYS = (["up", "right", "down", "left"] as const).map((d) => ({ b: `dpad_${d}`, d: key("up"), r: ROT[d] }));

  const FACE_BTNS = [
    { b: "triangle", dx: 0, dy: -27 },
    { b: "circle", dx: 27, dy: 0 },
    { b: "cross", dx: 0, dy: 27 },
    { b: "square", dx: -27, dy: 0 },
  ];

  // Speaker grille: small holes in a rounded block.
  const GRILLE: [number, number][] = [];
  for (let r = -2; r <= 2; r++) {
    const n = Math.abs(r) === 2 ? 7 : 9;
    for (let i = 0; i < n; i++) GRILLE.push([240 + (i - (n - 1) / 2) * 5.2, 147 + r * 4.6]);
  }

  const fingers = $derived(
    input
      ? input.touch
          .filter((t) => t.active)
          .map((t) => ({ x: 176 + (t.x / 1920) * 128, y: 42 + (t.y / 1080) * 70 }))
      : [],
  );
  const l2 = $derived((input?.l2 ?? 0) / 255);
  const r2 = $derived((input?.r2 ?? 0) / 255);
</script>

<defs>
  <linearGradient id="{id}-shell" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#fbfbfd" />
    <stop offset="0.5" stop-color="#eceef2" />
    <stop offset="1" stop-color="#cdd1d9" />
  </linearGradient>
  <radialGradient id="{id}-sheen" cx="0.32" cy="0.18" r="0.6">
    <stop offset="0" stop-color="#fff" stop-opacity="0.9" />
    <stop offset="1" stop-color="#fff" stop-opacity="0" />
  </radialGradient>
  <linearGradient id="{id}-core" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#2a2c32" />
    <stop offset="0.45" stop-color="#18191d" />
    <stop offset="1" stop-color="#0b0c0e" />
  </linearGradient>
  <linearGradient id="{id}-pad" x1="0" y1="0" x2="0" y2="1">
    {#if edge}
      <stop offset="0" stop-color="#2b2d33" />
      <stop offset="1" stop-color="#121316" />
    {:else}
      <stop offset="0" stop-color="#ffffff" />
      <stop offset="1" stop-color="#e3e5ea" />
    {/if}
  </linearGradient>
  <clipPath id="{id}-clip"><path d={SHELL} /></clipPath>
  <clipPath id="{id}-l2"><path d={L2} /></clipPath>
  <clipPath id="{id}-r2"><path d={R2} /></clipPath>
</defs>
<CommonDefs {id} />

<!-- Triggers sit behind the shell; their fill shows how far they are pressed. -->
{#each [{ d: L2, v: l2, clip: "l2", x0: 152, x1: 63 }, { d: R2, v: r2, clip: "r2", x0: 328, x1: 417 }] as tr (tr.clip)}
  <path class="trigger" d={tr.d} fill="url(#{id}-trig)" />
  {#if tr.v > 0}
    <rect
      class="trigger-fill"
      clip-path="url(#{id}-{tr.clip})"
      x={Math.min(tr.x0, tr.x0 + (tr.x1 - tr.x0) * tr.v)}
      y="15"
      width={Math.abs(tr.x1 - tr.x0) * tr.v}
      height="34"
    />
  {/if}
{/each}

<g filter="url(#{id}-shadow)">
  <path d={SHELL} fill="url(#{id}-shell)" />
</g>
<g clip-path="url(#{id}-clip)">
  <path d={SHELL} fill="url(#{id}-sheen)" opacity="0.7" />
  <!-- Black core, with a dark seam and a soft top sheen. -->
  <path d={CORE} fill="url(#{id}-core)" />
  <path d={CORE} fill="none" stroke="#000" stroke-opacity="0.55" stroke-width="2" />
  <path d={CORE} fill="none" stroke="#fff" stroke-opacity="0.09" stroke-width="1" transform="translate(0 1.5)" />
  <!-- Ambient occlusion along the outline. -->
  <path d={SHELL} fill="none" stroke="#3b4150" stroke-opacity="0.35" stroke-width="14" filter="url(#{id}-blur)" />
</g>
<path d={SHELL} fill="none" stroke="#a9aeb9" stroke-width="1.2" />

<!-- Shoulder buttons along the top edge. -->
<path class="bumper" class:on={has("l1")} d={L1} />
<path class="bumper" class:on={has("r1")} d={R1} />

<!-- Light bars on both sides of the touchpad. -->
<path class="bar-base" d={BAR_L} />
<path class="bar-base" d={BAR_R} />
{#if glow.alpha > 0.02}
  <g style="--lb:{glow.vivid}" opacity={glow.alpha}>
    <path class="bar-bloom" d={BAR_L} filter="url(#{id}-bloom)" />
    <path class="bar-bloom" d={BAR_R} filter="url(#{id}-bloom)" />
    <path class="bar" d={BAR_L} />
    <path class="bar" d={BAR_R} />
  </g>
{/if}

<!-- Touchpad. -->
<path d={PAD} fill="#000" opacity="0.18" transform="translate(0 1.6)" filter="url(#{id}-soft)" />
<path d={PAD} fill="url(#{id}-pad)" stroke={edge ? "#060607" : "#bfc3cb"} stroke-width="1" />
<path d="M178 39.5L302 39.5" stroke="#fff" stroke-opacity={edge ? 0.12 : 0.9} stroke-width="1.5" stroke-linecap="round" />
{#if has("touchpad")}
  <path class="pad-press" d={PAD} />
{/if}
{#each fingers as p, i (i)}
  <circle class="finger" cx={p.x} cy={p.y} r="6" />
{/each}

<!-- Create and Options. -->
{#each [{ b: "share", x: 151, r: -22 }, { b: "options", x: 329, r: 22 }] as s (s.b)}
  <g transform="rotate({s.r} {s.x} 52)">
    <rect x={s.x - 3.6} y="43" width="7.2" height="18" rx="3.6" fill="#0d0e10" opacity="0.35" transform="translate(0 1)" />
    <rect class="key" fill="url(#{id}-btn)" class:on={has(s.b)} x={s.x - 3.6} y="43" width="7.2" height="18" rx="3.6" />
  </g>
{/each}

<!-- D-pad. -->
{#each KEYS as k (k.b)}
  <g transform="rotate({k.r} {DPAD.x} {DPAD.y})">
    <path d={k.d} fill="#000" opacity="0.3" transform="translate(0 1.5)" filter="url(#{id}-soft)" />
    <path class="key" fill="url(#{id}-btn)" class:on={has(k.b)} d={k.d} />
    <path class="key-hi" d="M{DPAD.x - 7} {DPAD.y - 34.5}L{DPAD.x + 7} {DPAD.y - 34.5}" />
  </g>
{/each}

<!-- Face buttons. -->
{#each FACE_BTNS as f (f.b)}
  {@const x = FACE.x + f.dx}
  {@const y = FACE.y + f.dy}
  <g class="face" class:on={has(f.b)}>
    <circle cx={x} cy={y + 1.6} r="13.5" fill="#000" opacity="0.3" filter="url(#{id}-soft)" />
    <circle class="key" fill="url(#{id}-btn)" cx={x} cy={y} r="13" />
    <path class="key-hi" d="M{x - 8.5} {y - 8}A12 12 0 0 1 {x + 6} {y - 10.6}" />
    {#if f.b === "triangle"}
      <path class="sym" d="M{x} {y - 6.2}L{x + 6} {y + 4.2}L{x - 6} {y + 4.2}Z" />
    {:else if f.b === "circle"}
      <circle class="sym" cx={x} cy={y} r="5.6" />
    {:else if f.b === "cross"}
      <path class="sym" d="M{x - 5} {y - 5}L{x + 5} {y + 5}M{x + 5} {y - 5}L{x - 5} {y + 5}" />
    {:else}
      <rect class="sym" x={x - 5} y={y - 5} width="10" height="10" />
    {/if}
  </g>
{/each}

<!-- Player LEDs and speaker grille. -->
{#each [0, 1, 2, 3, 4] as i (i)}
  <circle class="led" class:on={leds & (1 << i)} cx={228 + i * 6} cy="127.5" r="1.7" />
{/each}
{#each GRILLE as [x, y], i (i)}
  <circle cx={x} cy={y} r="1.35" fill="#020203" />
  <circle cx={x} cy={y + 0.9} r="1.1" fill="#fff" opacity="0.05" />
{/each}

<!-- PS button and mute. -->
<circle cx="240" cy="177.5" r="9.5" fill="#000" opacity="0.45" filter="url(#{id}-soft)" />
<circle class="key" fill="url(#{id}-btn)" class:on={has("ps")} cx="240" cy="176" r="9" />
<path class="key-hi" d="M234 171A8 8 0 0 1 244 170" />
<rect x="229" y="194" width="22" height="7.5" rx="3.75" fill="#000" opacity="0.5" transform="translate(0 1)" />
<rect class="key" fill="url(#{id}-btn)" class:on={has("mute")} x="229" y="194" width="22" height="7.5" rx="3.75" />

{#if edge}
  <!-- Fn buttons and back paddles of the Edge. -->
  <rect class="key" fill="url(#{id}-btn)" class:on={has("left_fn")} x="211" y="204" width="11" height="5" rx="2.5" />
  <rect class="key" fill="url(#{id}-btn)" class:on={has("right_fn")} x="258" y="204" width="11" height="5" rx="2.5" />
  <path class="paddle" class:on={has("left_paddle")} d="M70 300Q86 296 92 284" />
  <path class="paddle" class:on={has("right_paddle")} d={flipX("M70 300Q86 296 92 284")} />
{/if}

<!-- Sticks: a dark well and a textured cap that moves with the stick. -->
{#each [{ s: LS, b: "l3", x: input?.lx, y: input?.ly }, { s: RS, b: "r3", x: input?.rx, y: input?.ry }] as st (st.b)}
  <Stick {id} x={st.s.x} y={st.s.y} dx={stickOffset(st.x, 7)} dy={stickOffset(st.y, 7)} on={has(st.b)} />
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
    stroke: #2a2c32;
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
    stroke: #c9cdd5;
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
    stroke-width: 9;
    stroke-linecap: round;
    opacity: 0.85;
  }
  .pad-press {
    fill: var(--pc);
    opacity: 0.28;
  }
  .finger {
    fill: var(--pc);
    stroke: #fff;
    stroke-width: 1.5;
    filter: drop-shadow(0 0 6px var(--pc));
  }
  /* Buttons: dark translucent plastic; pressed ones light up in the player color. */
  .key {
    stroke: #08090b;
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
    stroke-opacity: 0.22;
    stroke-width: 1.2;
    stroke-linecap: round;
  }
  .sym {
    fill: none;
    stroke: #aeb3bd;
    stroke-width: 1.9;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .face.on .sym {
    stroke: var(--pc-ink);
  }
  .led {
    fill: #2c2e34;
  }
  .led.on {
    fill: #fff;
    filter: drop-shadow(0 0 3px #fff);
  }
  /* The back paddles are under the grips: only shown while pressed. */
  .paddle {
    fill: none;
    stroke: var(--pc);
    stroke-width: 5;
    stroke-linecap: round;
    opacity: 0;
    transition: opacity 0.12s ease-out;
  }
  .paddle.on {
    opacity: 1;
    filter: drop-shadow(0 0 6px var(--pc));
    transition: none;
  }
</style>
