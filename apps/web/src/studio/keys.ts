/** Every studio shortcut, in TanStack Hotkeys' notation: `Mod` is ⌘ on a Mac and Ctrl elsewhere. */
export const KEYS = {
	run: 'Mod+Enter',
	save: 'Mod+S',
	format: 'Mod+Shift+F',
	undo: 'Mod+Z',
	redo: 'Mod+Shift+Z',
	console: 'Mod+J',
	sidebar: 'Mod+B',
	project: 'Mod+,',
	commands: 'Mod+K',
	quickOpen: 'Mod+P',
	popout: 'Mod+Alt+P',
} as const;

export type KeyName = keyof typeof KEYS;
export type Hotkey = (typeof KEYS)[KeyName];

/**
 * Whether a key press asks to undo or redo.
 * @param event The key press.
 * @returns Which one, or nothing for any other key.
 */
export function historyKey(event: KeyboardEvent): 'undo' | 'redo' | undefined {
	if ((!event.metaKey && !event.ctrlKey) || event.altKey) {
		return undefined;
	}

	const key = event.key.toLowerCase();

	if (key === 'z') {
		return event.shiftKey ? 'redo' : 'undo';
	}

	return key === 'y' ? 'redo' : undefined;
}
