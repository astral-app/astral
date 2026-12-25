import { pluginFiles, type PluginFiles } from './workspace/plugin-files';

const SOURCE_MESSAGE = 'astral.source';

export type EditorSource = { source: string; title: string; files: PluginFiles };

/**
 * Reads the addon source an editor that frames the phone sends it, as the VS Code panel does on every edit.
 * @param event A message the page received.
 * @param parent The window framing the page.
 * @returns The main.lua, the plugin's other files and its folder's name, or undefined when the message is not one.
 */
export function editorSource(
	event: MessageEvent<unknown>,
	parent: Window,
): EditorSource | undefined {
	const data = event.data;

	if (event.source !== parent || parent === window || !data || typeof data !== 'object') {
		return undefined;
	}

	const { kind, source, title, modules } = data as Record<string, unknown>;

	if (kind !== SOURCE_MESSAGE || typeof source !== 'string') {
		return undefined;
	}

	return {
		source,
		title: typeof title === 'string' ? title : '',
		files: pluginFiles(modules) ?? {},
	};
}
