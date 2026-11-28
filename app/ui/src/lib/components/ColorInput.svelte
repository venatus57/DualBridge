<script lang="ts">
  import { contrastText, fromHex, toHex } from "../color";
  import type { Rgb } from "../types";

  let {
    value,
    onchange,
    label = "",
    presets = true,
  }: { value: Rgb; onchange: (c: Rgb) => void; label?: string; presets?: boolean } = $props();

  const PRESETS = [
    "#FF1010", "#FF7800", "#FFD200", "#00DC3C", "#00DCDC",
    "#0040FF", "#8C28FF", "#FF28A0", "#FFFFFF",
  ];
  const hex = $derived(toHex(value));
</script>

<div class="color-input">
  {#if label}<span class="name">{label}</span>{/if}
  <div class="row">
    <label class="swatch" style="--c:{hex};--c-ink:{contrastText(hex)}" title={hex}>
      <input type="color" value={hex} oninput={(e) => onchange(fromHex(e.currentTarget.value))} aria-label={label || hex} />
      <span class="hex">{hex}</span>
    </label>
    {#if presets}
      <div class="presets">
        {#each PRESETS as p (p)}
          <button
            type="button"
            class="preset"
            class:active={p === hex}
            style="--c:{p}"
            aria-label={p}
            onclick={() => onchange(fromHex(p))}
          ></button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .color-input {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .name {
    font-weight: 550;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }
  .swatch {
    position: relative;
    isolation: isolate;
    width: 92px;
    height: 38px;
    display: flex;
    align-items: flex-end;
    padding: 0 0 5px 12px;
    cursor: pointer;
    color: var(--c-ink);
  }
  .swatch::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    background: var(--c);
    box-shadow:
      inset 0 0 0 1px rgba(255, 255, 255, 0.25),
      0 0 22px -6px var(--c);
  }
  .swatch:hover::before {
    box-shadow:
      inset 0 0 0 2px rgba(255, 255, 255, 0.6),
      0 0 26px -4px var(--c);
  }
  .swatch:focus-within::before {
    box-shadow:
      0 0 0 2px var(--ink-0),
      0 0 0 4px var(--volt);
  }
  .swatch input {
    position: absolute;
    inset: 0;
    opacity: 0;
    cursor: pointer;
  }
  .hex {
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 10px;
    letter-spacing: 0.04em;
    pointer-events: none;
  }
  .presets {
    display: flex;
    gap: 7px;
    flex-wrap: wrap;
    padding-left: 3px;
  }
  .preset {
    --b-bg: var(--c);
    --b-bg-hover: var(--c);
    width: 22px;
    height: 24px;
    padding: 0;
  }
  .preset::before {
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
  }
  .preset:hover {
    transform: translateY(-2px);
  }
  .preset.active::before {
    box-shadow:
      0 0 0 2px var(--ink-1),
      0 0 0 4px var(--paper);
  }
</style>
