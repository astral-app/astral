import { DISCORD_ICONS } from "./discord-icons.ts";

let overrides = $state(new Map<string, string>());

export function setIconOverrides(next: Map<string, string>) {
	overrides = next;
}

export function iconSource(value: string): string | undefined {
	if (/^(https?|blob):/.test(value)) return value;
	const name = value.replace(/^res:\/\//, "").replace(/(@\dx)?\.png$/, "");
	return overrides.get(name) ?? discordIcon(name) ?? discordIcon(name.replace(/^rn_/, ""));
}

function discordIcon(name: string): string | undefined {
	return DISCORD_ICONS.has(name) ? `/discord-icons/${name}.png` : undefined;
}
