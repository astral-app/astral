const pictures = import.meta.glob<string>('../../../../../packages/assets/plugin-icons/*.png', {
	query: '?url',
	import: 'default',
	eager: true,
});

/** The pictures of the icons the marketplace has for plugins, by the name a manifest uses. */
export const PLUGIN_ICONS: Record<string, string> = Object.fromEntries(
	Object.entries(pictures).map(([path, url]) => [
		path.slice(path.lastIndexOf('/') + 1, -'.png'.length),
		url,
	]),
);
