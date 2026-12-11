export type SettingLabel = { key: string; title: string };

let pending: Promise<SettingLabel[]> | undefined;

/**
 * Discord's searchable setting titles, decoded from Phoenix's settings-search.bin.
 * @returns The labels.
 */
export function loadSettingLabels(): Promise<SettingLabel[]> {
	pending ??= import('./settings-search.toml').then(
		({ default: table }) => table.settings as SettingLabel[],
	);

	return pending;
}

/**
 * The titles that contain every word of the query, without repeats.
 * @param labels The labels.
 * @param query What was typed.
 * @returns The matching titles.
 */
export function searchSettings(labels: SettingLabel[], query: string): string[] {
	const words = query.toLowerCase().split(/\s+/).filter(Boolean);

	if (words.length === 0) {
		return [];
	}

	const titles = labels
		.map((label) => label.title)
		.filter((title) => words.every((word) => title.toLowerCase().includes(word)));

	return [...new Set(titles)];
}
