<svelte:options namespace="svg" />

<script lang="ts">
  // Gradients and filters shared by the controller drawings. `id` keeps them
  // unique when several controllers are on screen.
  let { id }: { id: string } = $props();
</script>

<defs>
  <!-- Dark glossy plastic for buttons. -->
  <radialGradient id="{id}-btn" cx="0.4" cy="0.32" r="0.75">
    <stop offset="0" stop-color="#555a64" />
    <stop offset="0.55" stop-color="#2a2c33" />
    <stop offset="1" stop-color="#15161a" />
  </radialGradient>
  <!-- Stick: recessed well, rubber cap and concave top. -->
  <radialGradient id="{id}-well" cx="0.5" cy="0.42" r="0.55">
    <stop offset="0" stop-color="#030304" />
    <stop offset="0.78" stop-color="#101114" />
    <stop offset="1" stop-color="#34363c" />
  </radialGradient>
  <radialGradient id="{id}-cap" cx="0.42" cy="0.36" r="0.7">
    <stop offset="0" stop-color="#3a3d44" />
    <stop offset="0.6" stop-color="#1f2024" />
    <stop offset="1" stop-color="#0c0d0f" />
  </radialGradient>
  <radialGradient id="{id}-dish" cx="0.62" cy="0.68" r="0.75">
    <stop offset="0" stop-color="#3b3e45" />
    <stop offset="1" stop-color="#121316" />
  </radialGradient>
  <linearGradient id="{id}-trig" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#4a4d55" />
    <stop offset="1" stop-color="#1b1c20" />
  </linearGradient>
  <filter id="{id}-shadow" x="-20%" y="-20%" width="140%" height="160%">
    <feDropShadow dx="0" dy="12" stdDeviation="12" flood-color="#000" flood-opacity="0.55" />
  </filter>
  <filter id="{id}-blur"><feGaussianBlur stdDeviation="5" /></filter>
  <filter id="{id}-soft"><feGaussianBlur stdDeviation="1.2" /></filter>
  <filter id="{id}-bloom" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="4" /></filter>
</defs>
