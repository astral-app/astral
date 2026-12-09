<script lang="ts">
	let { on, change, label = "Toggle" }: { on: boolean; change: (next: boolean) => void; label?: string } = $props();
</script>

<button
	class="switch"
	class:on
	type="button"
	role="switch"
	aria-checked={on}
	aria-label={label}
	onclick={(event) => {
		event.stopPropagation();
		change(!on);
	}}><span class="knob"></span></button
>
