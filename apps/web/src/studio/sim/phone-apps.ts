import { createSignal } from 'solid-js';

import type { App } from '~/studio/engine/rust/phone-device.gen';

import list from './phone-apps.toml';

export const PHONE_APPS: App[] = list.apps;

const [installed, setInstalled] = createSignal<string[]>([]);

export {
	/** The names of the apps on the phone beside Discord. */
	installed as installedApps,
};

/**
 * The apps on the phone beside Discord, and the links each opens.
 * @returns The apps.
 */
export function appsOnPhone(): App[] {
	return PHONE_APPS.filter(({ name }) => installed().includes(name));
}

/**
 * Puts an app on the phone, or takes it off.
 * @param name The app's name.
 * @param on Whether the phone has it.
 */
export function installApp(name: string, on: boolean) {
	setInstalled((names) => [...names.filter((other) => other !== name), ...(on ? [name] : [])]);
}
