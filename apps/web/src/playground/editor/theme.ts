import type { editor } from 'monaco-editor/editor/editor.api';

/** The theme's name in Monaco. */
export const THEME = 'astral';

type Rgba = [number, number, number, number];

// Syntax colours sit on the site palette, with more chroma than its pastels so code reads at a glance.
const SYNTAX: [token: string, colour: string, style?: string][] = [
	['keyword', 'oklch(0.76 0.16 350)'],
	['string', 'oklch(0.8 0.14 55)'],
	['string.escape', 'oklch(0.86 0.13 95)'],
	['delimiter.interpolation', 'oklch(0.86 0.13 95)'],
	['number', 'oklch(0.86 0.13 95)'],
	['namespace', 'oklch(0.76 0.17 292)', 'bold'],
	['predefined', 'oklch(0.8 0.12 175)'],
	['type', 'oklch(0.82 0.12 220)'],
	['function', 'oklch(0.8 0.14 320)'],
];

function rgba(colour: string): Rgba {
	const canvas = document.createElement('canvas');

	canvas.width = canvas.height = 1;

	const context = canvas.getContext('2d', { willReadFrequently: true });

	if (!context) {
		return [0, 0, 0, 255];
	}

	context.fillStyle = colour;
	context.fillRect(0, 0, 1, 1);

	const [red, green, blue, alpha] = context.getImageData(0, 0, 1, 1).data;

	return [red, green, blue, alpha];
}

function hex([red, green, blue]: Rgba, alpha?: number): string {
	const parts = [red, green, blue];

	if (alpha !== undefined) {
		parts.push(Math.round(alpha * 255));
	}

	return `#${parts.map((part) => part.toString(16).padStart(2, '0')).join('')}`;
}

function mix(top: Rgba, bottom: Rgba, amount: number): Rgba {
	return [0, 1, 2, 3].map((index) =>
		Math.round(top[index] * amount + bottom[index] * (1 - amount)),
	) as Rgba;
}

/**
 * Builds the editor theme from the site's tokens as they resolve under the editor's host.
 * @param host The element the editor mounts in; its background becomes the editor's.
 * @returns The Monaco theme.
 */
export function astralTheme(host: HTMLElement): editor.IStandaloneThemeData {
	const style = getComputedStyle(host);

	function token(name: string): Rgba {
		return rgba(style.getPropertyValue(name).trim() || '#000');
	}

	const background = rgba(style.backgroundColor);
	const surface: Rgba = background[3] === 0 ? token('--surface') : background;
	const fg = token('--fg');
	const fg2 = token('--fg-2');
	const fg3 = token('--fg-3');
	const accent = token('--accent');
	const popup = token('--pop-bg');
	const danger = token('--danger');
	const warn = token('--warn');
	const none = '#00000000';

	return {
		base: 'vs-dark',
		inherit: true,
		rules: [
			{ token: '', foreground: hex(fg).slice(1) },
			{
				token: 'comment',
				foreground: hex(mix(fg3, surface, 0.75)).slice(1),
				fontStyle: 'italic',
			},
			{ token: 'operator', foreground: hex(fg2).slice(1) },
			{ token: 'delimiter', foreground: hex(fg2).slice(1) },
			...SYNTAX.map(([name, colour, fontStyle]) => ({
				token: name,
				foreground: hex(rgba(colour)).slice(1),
				fontStyle,
			})),
		],
		colors: {
			'editor.background': hex(surface),
			'editor.foreground': hex(fg),
			'editorGutter.background': hex(surface),
			'editorCursor.foreground': hex(accent),
			'editor.selectionBackground': hex(accent, 0.35),
			'editor.inactiveSelectionBackground': hex(accent, 0.18),
			'editor.selectionHighlightBackground': hex(accent, 0.16),
			'editor.wordHighlightBackground': hex(fg, 0.08),
			'editor.wordHighlightStrongBackground': hex(fg, 0.12),
			'editor.findMatchBackground': hex(accent, 0.45),
			'editor.findMatchHighlightBackground': hex(accent, 0.2),
			'editor.lineHighlightBackground': hex(fg, 0.035),
			'editor.lineHighlightBorder': none,
			'editorLineNumber.foreground': hex(mix(fg3, surface, 0.55)),
			'editorLineNumber.activeForeground': hex(fg2),
			'editorIndentGuide.background1': hex(fg, 0.07),
			'editorIndentGuide.activeBackground1': hex(fg, 0.2),
			'editorWhitespace.foreground': hex(fg, 0.15),
			'editorBracketMatch.background': hex(accent, 0.22),
			'editorBracketMatch.border': none,
			'editorBracketHighlight.foreground1': hex(token('--violet')),
			'editorBracketHighlight.foreground2': hex(token('--orchid')),
			'editorBracketHighlight.foreground3': hex(token('--indigo')),
			'editorBracketHighlight.unexpectedBracket.foreground': hex(danger),
			'editorError.foreground': hex(danger),
			'editorWarning.foreground': hex(warn),
			'editorInfo.foreground': hex(accent),
			'editorOverviewRuler.border': none,
			'editorOverviewRuler.errorForeground': hex(danger),
			'editorOverviewRuler.warningForeground': hex(warn),
			'editorStickyScroll.background': hex(surface),
			'editorStickyScrollHover.background': hex(fg, 0.05),
			'editorStickyScroll.shadow': '#00000059',
			'scrollbar.shadow': '#00000059',
			'scrollbarSlider.background': hex(fg, 0.1),
			'scrollbarSlider.hoverBackground': hex(fg, 0.16),
			'scrollbarSlider.activeBackground': hex(fg, 0.22),
			'minimap.background': hex(surface),
			focusBorder: none,
			contrastBorder: none,
			'widget.border': none,
			'widget.shadow': '#00000080',
			'editorWidget.background': hex(popup),
			'editorWidget.border': none,
			'editorWidget.foreground': hex(fg),
			'editorSuggestWidget.background': hex(popup),
			'editorSuggestWidget.border': none,
			'editorSuggestWidget.foreground': hex(fg2),
			'editorSuggestWidget.highlightForeground': hex(accent),
			'editorSuggestWidget.focusHighlightForeground': hex(fg),
			'editorSuggestWidget.selectedBackground': hex(fg, 0.08),
			'editorSuggestWidget.selectedForeground': hex(fg),
			'editorSuggestWidget.selectedIconForeground': hex(fg),
			'editorSuggestWidgetStatus.foreground': hex(fg3),
			'editorHoverWidget.foreground': hex(fg2),
			'editorHoverWidget.highlightForeground': hex(accent),
			'editorWidget.resizeBorder': none,
			foreground: hex(fg2),
			descriptionForeground: hex(fg3),
			'icon.foreground': hex(fg2),
			'toolbar.hoverBackground': hex(fg, 0.06),
			'sash.hoverBorder': none,
			'editorHoverWidget.background': hex(popup),
			'editorHoverWidget.border': none,
			'editorHoverWidget.statusBarBackground': hex(popup),
			'editorMarkerNavigation.background': hex(popup),
			'editorMarkerNavigationError.background': hex(danger),
			'editorMarkerNavigationWarning.background': hex(warn),
			'peekViewTitle.background': hex(popup),
			'quickInput.background': hex(popup),
			'quickInput.foreground': hex(fg),
			'quickInputTitle.background': hex(popup),
			'quickInputList.focusBackground': hex(fg, 0.08),
			'quickInputList.focusForeground': hex(fg),
			'quickInputList.focusIconForeground': hex(fg),
			'list.highlightForeground': hex(accent),
			'list.focusHighlightForeground': hex(fg),
			'list.hoverBackground': hex(fg, 0.05),
			'list.hoverForeground': hex(fg),
			'list.activeSelectionBackground': hex(fg, 0.08),
			'list.activeSelectionForeground': hex(fg),
			'list.activeSelectionIconForeground': hex(fg),
			'list.inactiveSelectionBackground': hex(fg, 0.06),
			'list.inactiveSelectionForeground': hex(fg),
			'list.focusBackground': hex(fg, 0.08),
			'list.focusForeground': hex(fg),
			'list.focusOutline': none,
			'list.focusAndSelectionOutline': none,
			'list.inactiveFocusOutline': none,
			'list.inactiveFocusBackground': hex(fg, 0.06),
			'pickerGroup.foreground': hex(fg3),
			'pickerGroup.border': none,
			'input.background': hex(fg, 0.06),
			'input.foreground': hex(fg),
			'input.border': none,
			'input.placeholderForeground': hex(fg3),
			'inputOption.activeBackground': hex(accent, 0.3),
			'inputOption.activeBorder': none,
			'inputValidation.errorBackground': hex(popup),
			'inputValidation.errorBorder': hex(danger),
			'keybindingLabel.background': hex(fg, 0.08),
			'keybindingLabel.border': none,
			'keybindingLabel.bottomBorder': none,
			'keybindingLabel.foreground': hex(fg2),
			'menu.background': hex(popup),
			'menu.foreground': hex(fg),
			'menu.selectionBackground': hex(fg, 0.06),
			'menu.selectionForeground': hex(fg),
			'menu.selectionBorder': none,
			'menu.separatorBackground': hex(fg, 0.08),
			'menu.border': none,
			'textLink.foreground': hex(accent),
			'textCodeBlock.background': hex(fg, 0.05),
		},
	};
}
