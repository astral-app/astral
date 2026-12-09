<script lang="ts">
	import { cssColor, parseArgb } from "../colors.ts";

	let { argb }: { argb: string | undefined } = $props();

	const color = $derived(parseArgb(argb));
</script>

<span class="builder-swatch" title={argb ?? ""} style:background={color ? cssColor(color) : undefined}></span>
