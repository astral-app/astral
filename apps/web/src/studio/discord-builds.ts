import { createSignal } from 'solid-js';

const INDEX = '/discord-builds/index.json';
const FOLDER = '/discord-builds/';

export type ArchivedBuild = {
	id: string;
	platform: 'ios' | 'android';
	version: string;
	palette: string;
};

function isArchivedBuild(value: unknown): value is ArchivedBuild {
	const build = value as Partial<ArchivedBuild> | null;

	return (
		typeof build === 'object' &&
		build !== null &&
		typeof build.id === 'string' &&
		(build.platform === 'ios' || build.platform === 'android') &&
		typeof build.version === 'string' &&
		typeof build.palette === 'string'
	);
}

const [builds, setBuilds] = createSignal<ArchivedBuild[]>([]);
const [chosenBuild, setChosenBuild] = createSignal<string>('');

export { builds as discordBuilds, chosenBuild };

/**
 * The name the studio shows for an archived Discord build.
 * @param build The build.
 * @returns Its platform and version, such as `iOS 358.0`.
 */
export function buildLabel(build: ArchivedBuild): string {
	return `${build.platform === 'ios' ? 'iOS' : 'Android'} ${build.version}`;
}

/**
 * Loads the list of Discord builds whose colours the studio keeps.
 * @returns The builds, newest first per platform; empty when the list can't be read.
 */
export async function loadDiscordBuilds(): Promise<ArchivedBuild[]> {
	if (builds().length > 0) {
		return builds();
	}

	try {
		const response = await fetch(INDEX);

		if (!response.ok) {
			throw new Error(`HTTP ${response.status}`);
		}

		const parsed: unknown = await response.json();
		const loaded = Array.isArray(parsed) ? parsed.filter(isArchivedBuild) : [];

		setBuilds(loaded);

		return loaded;
	} catch (error) {
		console.error('Failed to load the Discord build list:', error);

		return [];
	}
}

/**
 * Picks the Discord build the phone is drawn in and loads its palette.
 * @param id An archived build's id, or an empty string for the build the screens were captured in.
 * @returns The build's palette as TOML, or null for the captured build.
 */
export async function chooseDiscordBuild(id: string): Promise<string | null> {
	const build = builds().find((known) => known.id === id);

	if (!build) {
		setChosenBuild('');

		return null;
	}

	const response = await fetch(`${FOLDER}${build.palette}`);

	if (!response.ok) {
		throw new Error(`Failed to load the palette of ${build.id}: HTTP ${response.status}`);
	}

	const palette = await response.text();

	setChosenBuild(id);

	return palette;
}
