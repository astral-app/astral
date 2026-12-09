import { DISCORD_ICONS } from "./discord-icons.ts";

let overrides = $state(new Map<string, string>());

export function setIconOverrides(next: Map<string, string>) {
	overrides = next;
}

export function iconSource(value: string): string | undefined {
	if (/^(https?|blob):/.test(value)) return value;
	const name = value.replace(/^res:\/\//, "").replace(/(@\dx)?\.png$/, "");
	const plain = name.replace(/^rn_/, "").replace(/__\w+$/, "");
	return overrides.get(name) ?? discordIcon(name) ?? discordIcon(plain) ?? sizedIcon(plain);
}

const ICON_SIZES = [24, 20, 18, 16, 14, 12];

function discordIcon(name: string): string | undefined {
	return DISCORD_ICONS.has(name) ? `/discord-icons/${name}.png` : undefined;
}

function sizedIcon(name: string): string | undefined {
	const stem = name
		.replace(/^ic_mana_/, "")
		.split("_")
		.map((word) => word.charAt(0).toUpperCase() + word.slice(1))
		.join("");
	const size = ICON_SIZES.find((candidate) => DISCORD_ICONS.has(`${stem}Icon_${candidate}px`));
	return size === undefined ? undefined : `/discord-icons/${stem}Icon_${size}px.png`;
}
