<script lang="ts">
  // The controller seen from above, drawn like the real thing. Everything
  // pressed lights up in the player color, sticks move, triggers fill and
  // touchpad fingers show: a live mirror of the controller in the player's
  // hands.
  import { contrastText } from "../color";
  import type { InputView, Model } from "../types";
  import DualSenseArt from "./art/DualSenseArt.svelte";
  import DualShockArt from "./art/DualShockArt.svelte";
  import ProArt from "./art/ProArt.svelte";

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

  const ink = $derived(contrastText(color));
  const glow = $derived(light ?? color);
</script>

<svg class="mirror" viewBox="0 0 480 320" {width} aria-hidden="true" style="--pc:{color};--pc-ink:{ink}">
  {#if model === "dual_shock4"}
    <DualShockArt {input} light={glow} />
  {:else if model === "switch_pro"}
    <ProArt {input} {leds} />
  {:else}
    <DualSenseArt {input} {leds} light={glow} edge={model === "dual_sense_edge"} />
  {/if}
</svg>

<style>
  .mirror {
    display: block;
    height: auto;
    max-width: 100%;
    overflow: visible;
  }
</style>
