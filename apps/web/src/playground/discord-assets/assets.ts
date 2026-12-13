import { DISCORD_ASSETS, type DiscordAssetKind } from './names';

const EXTENSIONS: Record<DiscordAssetKind, string> = { lottie: 'lottie', rive: 'riv', svg: 'svg' };
const KNOWN: Record<DiscordAssetKind, Set<string>> = {
	lottie: new Set(DISCORD_ASSETS.lottie),
	rive: new Set(DISCORD_ASSETS.rive),
	svg: new Set(DISCORD_ASSETS.svg),
};

/**
 * Where the site serves one of Discord's bundled animations or vectors.
 * @param kind Lottie, Rive or SVG.
 * @param name The asset's name in Discord.
 * @returns The URL.
 */
export function discordAssetUrl(kind: DiscordAssetKind, name: string): string {
	return `/discord-assets/${kind}/${name}.${EXTENSIONS[kind]}`;
}

/**
 * Finds one of Discord's bundled animations or vectors by its `res://` name.
 * @param value A name or `res://` URI.
 * @param kind Lottie, Rive or SVG.
 * @returns The URL, or undefined when Discord ships no such asset.
 */
export function discordAsset(value: string, kind: DiscordAssetKind): string | undefined {
	const name = value.replace(/^res:\/\//, '');

	return KNOWN[kind].has(name) ? discordAssetUrl(kind, name) : undefined;
}

/**
 * The insert node that shows an asset, as Pluto, ready to paste into an `astral.ui.insert` call.
 * @param kind Lottie, Rive or SVG.
 * @param name The asset's name in Discord.
 * @returns The table literal.
 */
export function assetNode(kind: DiscordAssetKind, name: string): string {
	const uri = `res://${name}`;

	if (kind === 'lottie') {
		return `{ type = "lottie", uri = "${uri}", width = 48, height = 48 }`;
	}

	if (kind === 'rive') {
		return `{ type = "native", kind = "rive", props = { src = "${uri}" }, width = 96, height = 96 }`;
	}

	return `{ type = "image", icon = "${uri}", width = 48, height = 48 }`;
}
