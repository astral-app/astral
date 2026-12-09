<script lang="ts" module>
	const PATHS = {
		back: "M15 5l-7 7 7 7M8 12h12",
		chevron: "M9 6l6 6-6 6",
		search: "M11 4a7 7 0 1 1 0 14 7 7 0 0 1 0-14zM16.5 16.5L21 21",
		plus: "M12 5v14M5 12h14",
		emoji: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18zM8.5 14.5c1.9 2 5.1 2 7 0M9 9.5h.01M15 9.5h.01",
		mic: "M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM6 11a6 6 0 0 0 12 0M12 17v4",
		send: "M4 12l16-8-6 16-2.5-6.5L4 12z",
		hash: "M9 4L7 20M17 4l-2 16M4 9h16M3 15h16",
		members: "M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM2.5 20a6.5 6.5 0 0 1 13 0M16 4.3a3.5 3.5 0 0 1 0 6.4M18 14.5a6.5 6.5 0 0 1 3.5 5.5",
		reply: "M10 6L4 12l6 6M4 12h10a6 6 0 0 1 6 6",
		forward: "M14 6l6 6-6 6M20 12H10a6 6 0 0 0-6 6",
		thread: "M5 5h14v10H9l-4 4V5zM9 9h6M9 12h4",
		copy: "M9 9h11v11H9zM5 15H4V4h11v1",
		unread: "M4 5h16v11H8l-4 4V5zM17 3.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5z",
		pin: "M9 4h6l-1 6 3 3H7l3-3-1-6zM12 13v7",
		apps: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
		trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6",
		chat: "M4 5h16v11H8l-4 4V5z",
		settings: "M12 9a3 3 0 1 1 0 6 3 3 0 0 1 0-6zM12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1",
		bell: "M6 16V11a6 6 0 0 1 12 0v5l2 2H4l2-2zM10 21h4",
		star: "M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9L12 3z",
		link: "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
		edit: "M4 20h4L19 9l-4-4L4 16v4zM13 7l4 4",
		eye: "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM12 9a3 3 0 1 1 0 6 3 3 0 0 1 0-6z",
		info: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18zM12 11v6M12 7.5h.01",
	} as const;

	export type GlyphName = keyof typeof PATHS;
</script>

<script lang="ts">
	let { name, size = 22, stroke = 2 }: { name: GlyphName; size?: number; stroke?: number } = $props();
</script>

<svg class="glyph" viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" stroke-width={stroke} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
	<path d={PATHS[name]} />
</svg>
