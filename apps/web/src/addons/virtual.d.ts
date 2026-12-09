declare module "virtual:astral-addons" {
	export const addons: import("./types").Addon[];
}

declare module "virtual:astral-addons/count" {
	export const pluginCount: number;
}
