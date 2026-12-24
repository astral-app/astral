const SOURCE_MESSAGE = 'astral.source';

export type EditorSource = { source: string; title: string };

/**
 * Reads the addon source an editor that frames the phone sends it, as the VS Code panel does on every edit.
 * @param event A message the page received.
 * @param parent The window framing the page.
 * @returns The source and the addon's folder, or undefined when the message is not one.
 */
export function editorSource(
	event: MessageEvent<unknown>,
	parent: Window,
): EditorSource | undefined {
	const data = event.data;

	if (event.source !== parent || parent === window || !data || typeof data !== 'object') {
		return undefined;
	}

	const { kind, source, title } = data as { kind?: unknown; source?: unknown; title?: unknown };

	if (kind !== SOURCE_MESSAGE || typeof source !== 'string') {
		return undefined;
	}

	return { source, title: typeof title === 'string' ? title : '' };
}
