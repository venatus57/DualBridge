<script lang="ts">
  let {
    label,
    value = $bindable(),
    min = 0,
    max = 1,
    step = 0.01,
    format = (v: number) => String(v),
    hint = "",
    left = "",
    right = "",
    onchange,
  }: {
    label: string;
    value: number;
    min?: number;
    max?: number;
    step?: number;
    format?: (v: number) => string;
    hint?: string;
    left?: string;
    right?: string;
    onchange?: (v: number) => void;
  } = $props();

  const pct = $derived(((value - min) / (max - min)) * 100);
</script>

<div class="slider">
  <div class="top">
    <span class="name">{label}</span>
    <span class="value">{format(value)}</span>
  </div>
  <input
    type="range"
    {min}
    {max}
    {step}
    bind:value
    style="--pct: {pct}%"
    oninput={() => onchange?.(value)}
    aria-label={label}
  />
  {#if left || right}
    <div class="ends"><span>{left}</span><span>{right}</span></div>
  {/if}
  {#if hint}<p class="hint">{hint}</p>{/if}
</div>

<style>
  .slider {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 12px;
  }
  .name {
    font-weight: 550;
  }
  .value {
    font-family: var(--font-mono);
    font-stretch: 85%;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--volt);
    white-space: nowrap;
  }
  .ends {
    display: flex;
    justify-content: space-between;
    margin-top: -2px;
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 10px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  input[type="range"] {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 24px;
    margin: 0;
    background: transparent;
    cursor: pointer;
  }
  /* Track: volt fill over a dark rail with tick marks every 10 %. */
  input[type="range"]::-webkit-slider-runnable-track {
    height: 6px;
    background:
      linear-gradient(90deg, var(--volt) var(--pct), transparent var(--pct)),
      repeating-linear-gradient(90deg, rgba(242, 239, 230, 0.16) 0 1px, transparent 1px 10%),
      var(--ink-3);
  }
  /* Thumb: a slanted block. */
  input[type="range"]::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 12px;
    height: 22px;
    margin-top: -8px;
    border: 0;
    background: var(--paper);
    transform: skewX(var(--skew));
    box-shadow:
      0 0 0 2px var(--ink-0),
      0 0 16px -2px var(--volt);
    transition: background 0.12s;
  }
  input[type="range"]:hover::-webkit-slider-thumb {
    background: var(--volt);
  }
  input[type="range"]:focus-visible {
    outline: none;
  }
  input[type="range"]:focus-visible::-webkit-slider-thumb {
    box-shadow:
      0 0 0 2px var(--ink-0),
      0 0 0 4px var(--volt);
  }
  input[type="range"]::-moz-range-track {
    height: 6px;
    background: var(--ink-3);
  }
  input[type="range"]::-moz-range-progress {
    height: 6px;
    background: var(--volt);
  }
  input[type="range"]::-moz-range-thumb {
    width: 12px;
    height: 22px;
    border: 0;
    border-radius: 0;
    background: var(--paper);
    transform: skewX(var(--skew));
  }
</style>
