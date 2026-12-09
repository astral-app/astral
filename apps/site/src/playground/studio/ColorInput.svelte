<script lang="ts">
	import { argbHex, parseArgb, rgbHex } from "../colors.ts";

	let { value, change, keepAlpha = false }: { value: string; change: (value: string) => void; keepAlpha?: boolean } = $props();

	const shown = $derived.by(() => {
		const color = parseArgb(value);
		return color ? rgbHex(color) : "#5865f2";
	});

	function picked(event: Event & { currentTarget: HTMLInputElement }) {
		const next = parseArgb(event.currentTarget.value);
		if (!next) return;
		change(keepAlpha ? argbHex({ ...next, a: parseArgb(value)?.a ?? 255 }) : event.currentTarget.value.toUpperCase());
	}
</script>

<input class="builder-color" type="color" value={shown} oninput={picked} />
