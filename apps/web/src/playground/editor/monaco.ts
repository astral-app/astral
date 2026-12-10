import './features';

// Vite's `?worker` suffix makes the default export; the linter only sees the plain module.
// oxlint-disable-next-line import/default
import EditorWorker from 'monaco-editor/editor/editor.worker?worker';
import * as monaco from 'monaco-editor/editor/editor.api';

import type { ApiEntry } from '~/playground/engine/tools';

import { PLUTO, configuration, monarch } from './language';
import { registerIntellisense } from './intellisense';
import { THEME, astralTheme } from './theme';

export { monaco };

export type CreateOptions = { value: string; entries: () => Map<string, ApiEntry> };

let entries: () => Map<string, ApiEntry> = () => new Map();
let registered = false;

// Only the base editor worker: it diffs format edits and finds word-based suggestions. No language workers ship.
self.MonacoEnvironment = {
	getWorker: () => new EditorWorker(),
};

function register() {
	if (registered) {
		return;
	}

	registered = true;
	monaco.languages.register({
		id: PLUTO,
		extensions: ['.lua', '.pluto'],
		aliases: ['Pluto', 'Lua'],
	});
	monaco.languages.setMonarchTokensProvider(PLUTO, monarch);
	monaco.languages.setLanguageConfiguration(PLUTO, configuration);
	registerIntellisense(monaco, () => entries());
}

function addToggles(editor: monaco.editor.IStandaloneCodeEditor) {
	editor.addAction({
		id: 'astral.toggleWordWrap',
		label: 'View: Toggle Word Wrap',
		keybindings: [monaco.KeyMod.Alt | monaco.KeyCode.KeyZ],
		run: () =>
			editor.updateOptions({
				wordWrap:
					editor.getOption(monaco.editor.EditorOption.wordWrap) === 'off' ? 'on' : 'off',
			}),
	});
	editor.addAction({
		id: 'astral.toggleMinimap',
		label: 'View: Toggle Minimap',
		run: () =>
			editor.updateOptions({
				minimap: { enabled: !editor.getOption(monaco.editor.EditorOption.minimap).enabled },
			}),
	});
	editor.addAction({
		id: 'astral.toggleStickyScroll',
		label: 'View: Toggle Sticky Scroll',
		run: () =>
			editor.updateOptions({
				stickyScroll: {
					enabled: !editor.getOption(monaco.editor.EditorOption.stickyScroll).enabled,
				},
			}),
	});
	editor.addAction({
		id: 'astral.toggleWhitespace',
		label: 'View: Toggle Render Whitespace',
		run: () =>
			editor.updateOptions({
				renderWhitespace:
					editor.getOption(monaco.editor.EditorOption.renderWhitespace) === 'none'
						? 'all'
						: 'none',
			}),
	});
}

/**
 * Creates a Pluto editor in the site's theme.
 * @param host The element to mount in; its background and fonts set the theme.
 * @param options The starting text and the SDK entries for completions and hovers.
 * @returns The editor.
 */
export function createEditor(host: HTMLElement, options: CreateOptions) {
	register();
	entries = options.entries;
	monaco.editor.defineTheme(THEME, astralTheme(host));

	const style = getComputedStyle(host);
	const fontSize = parseFloat(style.fontSize) || 13;
	const editor = monaco.editor.create(host, {
		value: options.value,
		language: PLUTO,
		theme: THEME,
		fontFamily: style.getPropertyValue('--font-mono').trim() || 'monospace',
		fontSize,
		lineHeight: Math.round(fontSize * 1.55),
		fontLigatures: false,
		tabSize: 4,
		insertSpaces: false,
		detectIndentation: false,
		automaticLayout: true,
		fixedOverflowWidgets: true,
		padding: { top: 14, bottom: 14 },
		lineNumbersMinChars: 3,
		lineDecorationsWidth: 12,
		glyphMargin: false,
		minimap: { enabled: false },
		stickyScroll: { enabled: true },
		bracketPairColorization: { enabled: true },
		guides: { indentation: true, bracketPairs: 'active', highlightActiveIndentation: true },
		folding: true,
		showFoldingControls: 'mouseover',
		renderLineHighlight: 'all',
		smoothScrolling: true,
		cursorBlinking: 'smooth',
		cursorSmoothCaretAnimation: 'on',
		scrollBeyondLastLine: false,
		overviewRulerBorder: false,
		hideCursorInOverviewRuler: true,
		scrollbar: { verticalScrollbarSize: 10, horizontalScrollbarSize: 10, useShadows: false },
		suggest: { showWords: false, preview: true },
		quickSuggestions: { other: true, comments: false, strings: false },
		autoClosingBrackets: 'languageDefined',
		autoIndent: 'full',
		formatOnPaste: false,
		wordWrap: 'off',
		// The site's own menu opens instead (EditorMenu in context-menu.tsx).
		contextmenu: false,
		ariaLabel: 'Plugin source',
	});

	addToggles(editor);

	// The editor measures glyphs once; measure again when Fira Code finishes loading.
	void document.fonts.ready.then(() => monaco.editor.remeasureFonts());

	return editor;
}
