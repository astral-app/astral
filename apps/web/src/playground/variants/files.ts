import type { Workspace } from '~/playground/workspace/workspace';
import { MODES, type Studio } from '~/playground/studio';
import { examples } from '~/playground/examples';

/**
 * The project's name: the plugin's, or the theme's, icon pack's or font pack's.
 * @param studio The studio, for the mode and the addon names.
 * @param workspace The workspace, for the plugin's name.
 * @returns The name.
 */
export function projectName(studio: Studio, workspace: Workspace): string {
	const mode = studio.mode;

	if (mode === 'theme') {
		return studio.theme.name;
	}

	if (mode === 'icon-pack') {
		return studio.iconPack.name;
	}

	return mode === 'font-pack' ? studio.fontPack.name : workspace.title;
}

/**
 * @param studio The studio.
 * @returns The project's kind, like `Theme`.
 */
export function projectKind(studio: Studio): string {
	return MODES.find((entry) => entry.mode === studio.mode)?.label ?? '';
}

/** One plugin the file switchers list: the draft, or a saved plugin in its collection. */
export type FileEntry = {
	/** `draft`, or `collection:plugin` for a saved plugin. */
	id: string;
	name: string;
	/** The collection's name; empty for the draft. */
	folder: string;
	active: boolean;
	open: () => void;
};

/**
 * Every plugin a switcher lists: the unsaved draft first when there is one, then each collection's plugins.
 * @param workspace The workspace.
 * @returns The entries, in display order.
 */
export function fileEntries(workspace: Workspace): FileEntry[] {
	const open = workspace.collections.open;
	const entries: FileEntry[] = [];

	if (!open) {
		entries.push({
			id: 'draft',
			name: workspace.title,
			folder: '',
			active: true,
			open: () => undefined,
		});
	}

	for (const collection of workspace.collections.collections) {
		for (const plugin of collection.plugins) {
			const target = { collection: collection.id, plugin: plugin.id };

			entries.push({
				id: `${collection.id}:${plugin.id}`,
				name: plugin.name,
				folder: collection.name,
				active: open?.plugin === plugin.id,
				open: () => workspace.openPlugin(target),
			});
		}
	}

	return entries;
}

/**
 * Starts a plugin in the open plugin's collection, else the first, making one when there are none.
 * @param workspace The workspace.
 */
export function newPlugin(workspace: Workspace) {
	const collections = workspace.collections;
	const id =
		collections.open?.collection ??
		collections.collections[0]?.id ??
		collections.createCollection('My plugins').id;

	void workspace.newPlugin(id);
}

/**
 * Opens the file picker and imports each picked zip or `.lua` file as a collection.
 * @param workspace The workspace.
 */
export function importFiles(workspace: Workspace) {
	const input = document.createElement('input');

	input.type = 'file';
	input.accept = '.zip,.lua';
	input.multiple = true;
	input.addEventListener('change', () => void workspace.importFiles([...(input.files ?? [])]));
	input.click();
}

/**
 * What the open draft is, before its first edit saves it into a collection.
 * @param workspace The workspace.
 * @returns `Example` for an example, `Draft` for a shared or deleted plugin.
 */
export function draftKind(workspace: Workspace): string {
	return workspace.title in examples ? 'Example' : 'Draft';
}
