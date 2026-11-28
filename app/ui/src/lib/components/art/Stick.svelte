<svelte:options namespace="svg" />

<script lang="ts">
  // An analog stick: a dark well and a textured rubber cap that follows the
  // stick. Clicking it (L3/R3) rings the cap in the player color.
  let {
    id,
    x,
    y,
    dx = 0,
    dy = 0,
    on = false,
    cap = 24.5,
    well = 33.5,
  }: { id: string; x: number; y: number; dx?: number; dy?: number; on?: boolean; cap?: number; well?: number } =
    $props();

  const dish = $derived(cap * 0.67);
</script>

<circle cx={x} cy={y} r={well} fill="url(#{id}-well)" />
<path
  d="M{x - well * 0.78} {y + well * 0.66}A{well + 0.5} {well + 0.5} 0 0 0 {x + well * 0.78} {y + well * 0.66}"
  fill="none"
  stroke="#fff"
  stroke-opacity="0.12"
  stroke-width="1.2"
/>
<g class="stick" class:on transform="translate({dx} {dy})">
  <circle cx={x} cy={y + 3} r={cap + 0.5} fill="#000" opacity="0.6" filter="url(#{id}-soft)" />
  <circle class="cap" cx={x} cy={y} r={cap} fill="url(#{id}-cap)" />
  <circle cx={x} cy={y} r={cap * 0.87} fill="none" stroke="#45484f" stroke-width={cap * 0.147} stroke-dasharray="1.1 2.3" opacity="0.8" />
  <circle cx={x} cy={y} r={cap - 0.5} fill="none" stroke="#fff" stroke-opacity="0.1" stroke-width="1" />
  <circle cx={x} cy={y} r={dish} fill="url(#{id}-dish)" stroke="#08080a" stroke-width="1" />
  <path
    d="M{x + dish * 0.67} {y + dish * 0.36}A{dish * 0.8} {dish * 0.8} 0 0 1 {x + dish * 0.12} {y + dish * 0.8}"
    fill="none"
    stroke="#fff"
    stroke-opacity="0.14"
    stroke-width="1.4"
    stroke-linecap="round"
  />
</g>

<style>
  .stick.on .cap {
    stroke: var(--pc);
    stroke-width: 2.5;
    filter: drop-shadow(0 0 6px var(--pc));
  }
</style>
