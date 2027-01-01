import type { AddonFile } from './workspace/addon-files';
import { fromBase64 } from './workspace/base64';
import { pluginFiles, type PluginFiles } from './workspace/plugin-files';
import { pluginMedia } from './workspace/plugin-media';

const SOURCE_MESSAGE = 'astral.source';
const READY_MESSAGE = 'astral.ready';

export type EditorSource = {
	source: string;
	title: string;
	files: PluginFiles;
	media: AddonFile[];
};

function decoded(data: unknown) {
	try {
		return typeof data === 'string' ? fromBase64(data) : undefined;
	} catch {
		return undefined;
	}
}

function sentMedia(value: unknown): AddonFile[] {
	return pluginMedia(
		Object.entries(Object(value)).flatMap(([name, data]) => {
			const bytes = decoded(data);

			return bytes ? [{ name, bytes }] : [];
		}),
	);
}

/**
 * Tells an editor that frames the phone that it can send its addon now.
 * @param parent The window framing the page.
 */
export function askForSource(parent: Window) {
	if (parent !== window) {
		parent.postMessage({ kind: READY_MESSAGE }, '*');
	}
}

/**
 * Reads the addon source an editor that frames the phone sends it, as the VS Code panel does on every edit.
 * @param event A message the page received.
 * @param parent The window framing the page.
 * @returns The main.lua, the plugin's other files, its pictures and sounds and its folder's name, or undefined when the message is not one.
 */
export function editorSource(
	event: MessageEvent<unknown>,
	parent: Window,
): EditorSource | undefined {
	const data = event.data;

	if (event.source !== parent || parent === window || !data || typeof data !== 'object') {
		return undefined;
	}

	const { kind, source, title, modules, media } = data as Record<string, unknown>;

	if (kind !== SOURCE_MESSAGE || typeof source !== 'string') {
		return undefined;
	}

	return {
		source,
		title: typeof title === 'string' ? title : '',
		files: pluginFiles(modules) ?? {},
		media: sentMedia(media),
	};
}
