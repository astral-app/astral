import { chosenFiles, droppedFiles, type DroppedFile } from '~/studio/builders/dropped-files';
import { pickFiles } from '~/studio/builders/icon-pack';
import type { AddonFile } from '~/studio/workspace/addon-files';
import { MEDIA_ACCEPT, mediaType } from '~/studio/workspace/plugin-media';

const FOLDER = 'assets/';

function nameFor(path: string): string {
	const base = path.split('/').at(-1) ?? '';

	return base
		.normalize('NFD')
		.replaceAll(/[^\w.-]+/g, '-')
		.replace(/^[.-]+/, '')
		.replaceAll(/\.{2,}/g, '.');
}

/**
 * Names a new picture or sound the way the plugin keeps the ones it has.
 * @param path The file's name on the computer.
 * @param media The plugin's pictures and sounds.
 * @returns Its path in the plugin's folder.
 */
export function mediaPath(path: string, media: AddonFile[]): string {
	const name = nameFor(path);
	const known = media.find((file) => file.name.split('/').at(-1) === name);
	const [first] = media;
	const folder = first ? first.name.slice(0, first.name.lastIndexOf('/') + 1) : FOLDER;

	return known?.name ?? `${folder}${name}`;
}

async function named(files: DroppedFile[], media: AddonFile[]): Promise<AddonFile[]> {
	const found = files.some(({ path }) => mediaType(path))
		? files.filter(({ path }) => mediaType(path))
		: files;

	return Promise.all(
		found.map(async ({ path, read }) => ({
			name: mediaPath(path, media),
			bytes: await read(),
		})),
	);
}

/**
 * Reads the pictures and sounds dropped on a plugin.
 * @param event The drop.
 * @param media What the plugin has.
 * @returns The files under their new paths; other files only when nothing else was dropped.
 */
export async function droppedMedia(event: DragEvent, media: AddonFile[]): Promise<AddonFile[]> {
	return named(await droppedFiles(event), media);
}

/**
 * Asks for pictures and sounds with the browser's file picker.
 * @param media What the plugin has.
 * @returns The files under their new paths.
 */
export async function pickedMedia(media: AddonFile[]): Promise<AddonFile[]> {
	return named(await chosenFiles(await pickFiles(MEDIA_ACCEPT, true)), media);
}
