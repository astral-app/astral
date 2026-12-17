import { HighlightStyle, syntaxHighlighting } from '@codemirror/language';
import { EditorView } from '@codemirror/view';
import { tags } from '@lezer/highlight';

const SYNTAX = HighlightStyle.define([
	{ tag: tags.keyword, color: 'oklch(0.76 0.16 350)' },
	{ tag: tags.string, color: 'oklch(0.8 0.14 55)' },
	{ tag: [tags.escape, tags.special(tags.brace)], color: 'oklch(0.86 0.13 95)' },
	{ tag: tags.number, color: 'oklch(0.86 0.13 95)' },
	{ tag: tags.namespace, color: 'oklch(0.76 0.17 292)', fontWeight: 'bold' },
	{ tag: tags.standard(tags.variableName), color: 'oklch(0.8 0.12 175)' },
	{ tag: tags.typeName, color: 'oklch(0.82 0.12 220)' },
	{ tag: tags.function(tags.variableName), color: 'oklch(0.8 0.14 320)' },
	{ tag: tags.variableName, color: 'var(--fg)' },
	{ tag: [tags.operator, tags.punctuation, tags.bracket], color: 'var(--fg-2)' },
	{
		tag: tags.comment,
		color: 'color-mix(in oklch, var(--fg-3) 75%, var(--pg-code, var(--surface)))',
		fontStyle: 'italic',
	},
	{ tag: tags.invalid, color: 'var(--danger)' },
]);

const CHROME = EditorView.theme(
	{
		'&': {
			height: '100%',
			color: 'var(--fg)',
			backgroundColor: 'var(--pg-code, var(--surface))',
			fontSize: 'inherit',
		},
		'&.cm-focused': { outline: 'none' },
		'.cm-scroller': {
			fontFamily: 'var(--font-mono)',
			lineHeight: '1.55',
			paddingBlock: '14px',
		},
		'.cm-content': { caretColor: 'var(--accent)' },
		'.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--accent)', borderLeftWidth: '2px' },
		'&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, ::selection':
			{ backgroundColor: 'oklch(from var(--accent) l c h / 0.35)' },
		'.cm-selectionMatch': { backgroundColor: 'oklch(from var(--accent) l c h / 0.16)' },
		'.cm-searchMatch': { backgroundColor: 'oklch(from var(--accent) l c h / 0.2)' },
		'.cm-searchMatch.cm-searchMatch-selected': {
			backgroundColor: 'oklch(from var(--accent) l c h / 0.45)',
		},
		'.cm-activeLine': { backgroundColor: 'oklch(from var(--fg) l c h / 0.035)' },
		'.cm-gutters': {
			backgroundColor: 'var(--pg-code, var(--surface))',
			color: 'color-mix(in oklch, var(--fg-3) 55%, var(--pg-code, var(--surface)))',
			border: 'none',
		},
		'.cm-activeLineGutter': { backgroundColor: 'transparent', color: 'var(--fg-2)' },
		'.cm-matchingBracket': { backgroundColor: 'oklch(from var(--accent) l c h / 0.22)' },
		'.cm-tooltip': {
			border: 'none',
			borderRadius: 'var(--r-sm)',
			boxShadow: 'var(--sh-pop)',
			backgroundColor: 'var(--pop-bg)',
			color: 'var(--fg)',
			fontFamily: 'var(--font-body)',
			overflow: 'hidden',
		},
		'.cm-tooltip-autocomplete > ul > li[aria-selected]': {
			backgroundColor: 'oklch(from var(--accent) l c h / 0.25)',
			color: 'var(--fg)',
		},
		'.cm-tooltip-autocomplete > ul': { fontFamily: 'var(--font-mono)' },
		'.cm-completionDetail': { color: 'var(--fg-3)', fontStyle: 'normal' },
		'.cm-completionInfo': { padding: '8px 10px', maxWidth: '420px' },
		'.cm-panels': { backgroundColor: 'var(--pop-bg)', color: 'var(--fg)' },
		'.cm-panels input, .cm-panels button': { borderRadius: '8px' },
		'.cm-foldPlaceholder': {
			backgroundColor: 'var(--wash)',
			border: 'none',
			color: 'var(--fg-3)',
		},
		'.cm-diagnostic-error': { borderLeftColor: 'var(--danger)' },
		'.cm-diagnostic-warning': { borderLeftColor: 'var(--warn)' },
		'.cm-diagnostic-info': { borderLeftColor: 'var(--accent)' },
	},
	{ dark: true },
);

export const astralTheme = [CHROME, syntaxHighlighting(SYNTAX)];
