<script lang="ts">
  type Props = { fraction: number | null };
  let { fraction }: Props = $props();
  let pending = $derived(fraction === null);
  let percent = $derived(fraction === null ? 0 : Math.round(fraction * 100));
  let warn = $derived(fraction !== null && fraction >= 0.3);
</script>

<span class="gauge-row" role="img" aria-label={pending ? 'Null fraction pending' : `${percent}% null`}>
  <span class="track">
    <span class="fill" class:warn class:pending style:width={`${pending ? 100 : Math.min(100, percent)}%`}></span>
  </span>
  {#if percent > 0}<span class="label" class:warn aria-hidden="true">{percent}% null</span>{/if}
</span>

<style>
  .gauge-row { display: inline-flex; align-items: center; gap: 6px; flex: 1; min-width: 0; }
  /* Reads as a ruled scale across the seam even at zero nulls. */
  .track {
    position: relative;
    flex: 1;
    min-width: 12px;
    height: 3px;
    border-radius: 1.5px;
    background: color-mix(in srgb, var(--action) 15%, transparent);
    overflow: hidden;
  }
  .fill { position: absolute; inset: 0 auto 0 0; background: var(--glyph); border-radius: 1.5px; transition: width 180ms ease-out, opacity 180ms ease-out; }
  .fill.pending { opacity: 0.25; }
  @media (prefers-reduced-motion: reduce) { .fill { transition: none; } }
  .fill.warn { background: var(--warning-fill); }
  .label { font-family: var(--font-mono); font-size: 10.5px; color: var(--faint); flex: none; }
  .label.warn { color: var(--warning); }
</style>
