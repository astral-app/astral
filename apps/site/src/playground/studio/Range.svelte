<script lang="ts">
	let { value = $bindable(), min = 0, max = 1, step = 0.05 }: { value: number; min?: number; max?: number; step?: number } = $props();
</script>

<span class="builder-range">
	<input type="range" {min} {max} {step} bind:value />
	<span class="builder-readout">{value.toFixed(2)}</span>
</span>
