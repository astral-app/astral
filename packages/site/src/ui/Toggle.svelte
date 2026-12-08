<script lang="ts">
	import { Switch } from "bits-ui";

	let { checked = $bindable(), label }: { checked: boolean; label: string } = $props();
</script>

<label class="glass-toggle">
	<Switch.Root bind:checked class="glass-switch" aria-label={label}><Switch.Thumb class="glass-switch-thumb" /></Switch.Root>
	<span>{label}</span>
</label>
