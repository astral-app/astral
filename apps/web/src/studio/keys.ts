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
