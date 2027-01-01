import './editor.css';

import {
	autocompletion,
	closeBrackets,
	closeBracketsKeymap,
	completionKeymap,
} from '@codemirror/autocomplete';
import {
	defaultKeymap,
	history,
	historyKeymap,
	indentWithTab,
	toggleComment,
} from '@codemirror/commands';
import {
	bracketMatching,
	foldGutter,
	foldKeymap,
	indentOnInput,
	indentService,
	indentUnit,
} from '@codemirror/language';
import { lintGutter, setDiagnostics, type Action, type Diagnostic } from '@codemirror/lint';
import { highlightSelectionMatches, searchKeymap } from '@codemirror/search';
import {
	Compartment,
	EditorState,
	Prec,
	RangeSet,
	StateEffect,
	StateField,
} from '@codemirror/state';
import {
	Decoration,
	EditorView,
	GutterMarker,
	crosshairCursor,
	drawSelection,
	dropCursor,
	gutter,
	highlightActiveLine,
	highlightActiveLineGutter,
	highlightSpecialChars,
	keymap,
	lineNumbers,
	rectangularSelection,
	type DecorationSet,
} from '@codemirror/view';
import { createEffect, createSignal, onSettled, untrack } from 'solid-js';
import { matchesKeyboardEvent } from '@tanstack/solid-hotkeys';

import type { EarlierRun, LiveLine, Unran } from '~/studio/debugging/live-values';
import type { ApiEntry, Problem } from '~/studio/engine/tools';
import { KEYS, type Hotkey } from '~/studio/keys';
import { MAIN_FILE, type PluginFiles } from '~/studio/workspace/plugin-files';

import { EditorMenu } from './context-menu';
import { intellisense } from './intellisense';
import { patternHover } from './pattern-examples';
import { mediaPaths } from './media-paths';
import { applyFix, isLua, languageServerFeatures, openBeside } from './language-server';
import { navigationPanel } from './navigation-panel';
import { liveValues, setLiveValues, setUnran } from './live-values';
import { DECREASE_INDENT, INCREASE_INDENT, pluto } from './language';
import { astralTheme } from './theme';

const EDITOR_KEYS: Hotkey[] = [KEYS.undo, KEYS.redo];
const APP_KEYS = Object.values(KEYS).filter((keys) => !EDITOR_KEYS.includes(keys));

export type EditorApi = {
	replace(text: string): void;
	reveal(line: number): void;
	insert(text: string): void;
};

export type CodeEditorProps = {
	value: string;
	/** Whether it holds Lua, true by default. */
	lua?: boolean;
	entries: Map<string, ApiEntry>;
	/** The file's path in the plugin's folder, main.lua by default. */
	path?: string;
	/** Every file of the plugin, whose types the editor follows. */
	files?: PluginFiles;
	/** The paths of the plugin's pictures and sounds, offered inside strings. */
	media?: string[];
	/** Takes a change to several files at once. */
	onChangeFiles?: (files: PluginFiles, label: string) => void;
	problems: Problem[];
	onInput?: (value: string) => void;
	/** Takes a change back in the studio's own history, shared with the other editors. */
	onUndo?: () => void;
	onRedo?: () => void;
	onRun?: () => void;
	onFormat?: () => void;
	controls?: (api: EditorApi) => void;
	breakpoints?: number[];
	pausedLine?: number;
	heat?: Map<number, number>;
	values?: ReadonlyMap<number, LiveLine>;
	/** The lines that have not run since the addon started. */
	unran?: Unran;
	onEarlierValues?: (line: number) => Promise<EarlierRun[]>;
	onToggleBreakpoint?: (line: number) => void;
	/** Posts a text on the simulated phone. */
	onPost?: (text: string) => void;
	vim?: boolean;
};

type Marks = {
	breakpoints: readonly number[];
	paused?: number;
	problems: readonly Problem[];
	heat: ReadonlyMap<number, number>;
};

const THOUSAND = 1000;

const setMarks = StateEffect.define<Marks>();

class DotMarker extends GutterMarker {
	constructor(readonly kind: 'breakpoint' | 'paused') {
		super();
	}

	override eq(other: GutterMarker) {
		return other instanceof DotMarker && other.kind === this.kind;
	}

	override toDOM() {
		const dot = document.createElement('div');

		dot.className = `pg-${this.kind}`;
		return dot;
	}
}

const BREAKPOINT = new DotMarker('breakpoint');
const PAUSED = new DotMarker('paused');

function runsText(runs: number): string {
	return runs < THOUSAND ? String(runs) : `${(runs / THOUSAND).toFixed(1)}k`;
}

class RunsMarker extends GutterMarker {
	constructor(readonly runs: number) {
		super();
	}

	override eq(other: GutterMarker) {
		return other instanceof RunsMarker && other.runs === this.runs;
	}

	override toDOM() {
		const count = document.createElement('div');

		count.className = 'pg-runs';
		count.textContent = `${runsText(this.runs)}×`;
		count.title = `ran ${this.runs} times`;
		return count;
	}
}

function clampLine(state: EditorState, line: number) {
	return state.doc.line(Math.min(Math.max(1, line), state.doc.lines));
}

function lineDecorations(state: EditorState, marks: Marks): DecorationSet {
	const ranges = [];
	const seen = new Set<number>();

	for (const problem of marks.problems) {
		const line = clampLine(state, problem.line);

		if (seen.has(line.number) || problem.severity === 'info') {
			continue;
		}

		seen.add(line.number);
		ranges.push(Decoration.line({ class: `pg-mark-${problem.severity}` }).range(line.from));
	}

	if (marks.paused !== undefined && marks.paused <= state.doc.lines) {
		ranges.push(
			Decoration.line({ class: 'pg-paused-line' }).range(state.doc.line(marks.paused).from),
		);
	}

	for (const line of marks.heat.keys()) {
		if (line >= 1 && line <= state.doc.lines) {
			ranges.push(Decoration.line({ class: 'pg-ran-line' }).range(state.doc.line(line).from));
		}
	}

	return Decoration.set(ranges, true);
}

const EMPTY_MARKS: Marks = { breakpoints: [], problems: [], heat: new Map() };

const marksField = StateField.define<{ marks: Marks; lines: DecorationSet }>({
	create: () => ({ marks: EMPTY_MARKS, lines: Decoration.none }),
	update(value, transaction) {
		for (const effect of transaction.effects) {
			if (effect.is(setMarks)) {
				return {
					marks: effect.value,
					lines: lineDecorations(transaction.state, effect.value),
				};
			}
		}

		return transaction.docChanged
			? { ...value, lines: value.lines.map(transaction.changes) }
			: value;
	},
	provide: (field) => EditorView.decorations.from(field, (value) => value.lines),
});

function debugGutter(toggle: (line: number) => void) {
	return gutter({
		class: 'pg-debug-gutter',
		markers(view) {
			const { marks } = view.state.field(marksField);
			const ranges = [];
			const lines = [...new Set(marks.breakpoints)]
				.filter((line) => line <= view.state.doc.lines)
				.sort((a, b) => a - b);

			for (const line of lines) {
				ranges.push(
					(line === marks.paused ? PAUSED : BREAKPOINT).range(
						view.state.doc.line(line).from,
					),
				);
			}

			if (
				marks.paused !== undefined &&
				marks.paused <= view.state.doc.lines &&
				!lines.includes(marks.paused)
			) {
				ranges.push(PAUSED.range(view.state.doc.line(marks.paused).from));
			}

			return RangeSet.of(ranges, true);
		},
		lineMarkerChange: (update) =>
			update.transactions.some((transaction) =>
				transaction.effects.some((effect) => effect.is(setMarks)),
			),
		initialSpacer: () => BREAKPOINT,
		domEventHandlers: {
			mousedown(view, block) {
				toggle(view.state.doc.lineAt(block.from).number);
				return true;
			},
		},
	});
}

const heatGutter = gutter({
	class: 'pg-heat-gutter',
	markers(view) {
		const { marks } = view.state.field(marksField);
		const lines = [...marks.heat.entries()]
			.filter(([line]) => line >= 1 && line <= view.state.doc.lines)
			.sort(([left], [right]) => left - right);

		return RangeSet.of(
			lines.map(([line, runs]) => new RunsMarker(runs).range(view.state.doc.line(line).from)),
			true,
		);
	},
	lineMarkerChange: (update) =>
		update.transactions.some((transaction) =>
			transaction.effects.some((effect) => effect.is(setMarks)),
		),
});

function actionsFor({ message, fixes = [] }: Problem): Action[] {
	return fixes.map((name) => ({
		name,
		apply: (view, from, to) => applyFix(view, { from, to, message }, name),
	}));
}

function diagnostics(view: EditorView, problems: readonly Problem[]): Diagnostic[] {
	const { state } = view;
	const isFixable = isLua(view);

	return problems.map((problem) => {
		const line = clampLine(state, problem.line);
		const column = problem.column ? Math.min(problem.column - 1, line.length) : undefined;
		const word = column === undefined ? undefined : /^\w+/.exec(line.text.slice(column))?.[0];
		const start =
			column === undefined
				? line.from + (line.text.length - line.text.trimStart().length)
				: line.from + column;
		const end =
			column === undefined
				? line.to
				: start + (problem.length ?? Math.max(1, word?.length ?? 1));

		const diagnostic = {
			from: Math.min(start, line.to),
			to: Math.min(end, line.to),
			severity: problem.severity,
			message: problem.message,
			source: 'astral',
		};

		return isFixable && problem.severity !== 'info'
			? { ...diagnostic, actions: actionsFor(problem) }
			: diagnostic;
	});
}

const plutoIndent = indentService.of((context, position) => {
	const line = context.lineAt(position, -1);

	if (line.from === 0) {
		return 0;
	}

	const previous = context.state.doc.lineAt(Math.max(0, line.from - 1));
	const base =
		/^\s*/.exec(previous.text)?.[0].replace(/\t/g, ' '.repeat(context.unit)).length ?? 0;
	const after = context.textAfterPos(position);
	const opened = INCREASE_INDENT.test(previous.text) ? context.unit : 0;
	const closed = DECREASE_INDENT.test(after) ? context.unit : 0;

	return Math.max(0, base + opened - closed);
});

export function CodeEditor(props: CodeEditorProps) {
	let host!: HTMLDivElement;
	let syncing = false;
	const wrapping = new Compartment();
	const vimKeys = new Compartment();
	let vimWanted = false;
	const [view, setView] = createSignal<EditorView | undefined>(undefined, { ownedWrite: true });

	function write(current: EditorView, text: string) {
		const old = current.state.doc.toString();

		if (old === text) {
			return;
		}

		let start = 0;
		let end = 0;
		const shortest = Math.min(old.length, text.length);

		while (start < shortest && old[start] === text[start]) start += 1;

		while (end < shortest - start && old[old.length - 1 - end] === text[text.length - 1 - end])
			end += 1;

		current.dispatch({
			changes: {
				from: start,
				to: old.length - end,
				insert: text.slice(start, text.length - end),
			},
		});
	}

	function replace(text: string) {
		const current = view();

		if (current) {
			write(current, text);
		} else {
			props.onInput?.(text);
		}
	}

	function insert(text: string) {
		const current = view();

		if (!current) {
			return;
		}

		current.dispatch(current.state.replaceSelection(text));
		current.focus();
	}

	function reveal(line: number) {
		const current = view();

		if (!current) {
			return;
		}

		const target = clampLine(current.state, line);
		const first = target.from + (target.text.length - target.text.trimStart().length);

		current.dispatch({
			selection: { anchor: first, head: target.to },
			effects: EditorView.scrollIntoView(first, { y: 'center' }),
		});
		current.focus();
	}

	function keydown(event: KeyboardEvent) {
		if (matchesKeyboardEvent(event, 'Shift+F10')) {
			event.preventDefault();
			event.stopPropagation();
			event.target?.dispatchEvent(
				new MouseEvent('contextmenu', { bubbles: true, cancelable: true, composed: true }),
			);

			return;
		}

		const hotkey = APP_KEYS.find((keys) => matchesKeyboardEvent(event, keys));

		if (!hotkey) {
			return;
		}

		event.preventDefault();
		event.stopPropagation();

		if (hotkey === KEYS.run && props.onRun) {
			props.onRun();
		} else if (hotkey === KEYS.format && props.onFormat) {
			props.onFormat();
		} else {
			host.parentElement?.dispatchEvent(new KeyboardEvent('keydown', event));
		}
	}

	function toggleWrap(current: EditorView) {
		const wrapped = wrapping.get(current.state) === EditorView.lineWrapping;

		current.dispatch({ effects: wrapping.reconfigure(wrapped ? [] : EditorView.lineWrapping) });
		return true;
	}

	function sharedHistory() {
		const { onUndo, onRedo } = props;

		if (!onUndo || !onRedo) {
			return [];
		}

		const step = (go: () => void) => () => {
			go();

			return true;
		};

		return [
			{ key: 'Mod-z', run: step(onUndo), preventDefault: true },
			{ key: 'Mod-Shift-z', run: step(onRedo), preventDefault: true },
			{ key: 'Mod-y', run: step(onRedo), preventDefault: true },
		];
	}

	function luaExtensions() {
		const smarts = intellisense(() => props.entries);

		return [
			plutoIndent,
			mediaPaths.of(() => untrack(() => props.media ?? [])),
			autocompletion({ override: [smarts.completions], activateOnTyping: true }),
			pluto,
			...smarts.extensions,
			patternHover(() => props.onPost),
			...languageServerFeatures(props.path ?? MAIN_FILE),
			...navigationPanel(),
		];
	}

	function extensions() {
		return [
			lineNumbers(),
			...(props.onToggleBreakpoint
				? [debugGutter((line) => props.onToggleBreakpoint?.(line))]
				: []),
			...(props.heat ? [heatGutter] : []),
			foldGutter(),
			lintGutter(),
			highlightActiveLineGutter(),
			highlightSpecialChars(),
			history(),
			drawSelection(),
			dropCursor(),
			EditorState.allowMultipleSelections.of(true),
			indentOnInput(),
			indentUnit.of('\t'),
			EditorState.tabSize.of(4),
			bracketMatching(),
			closeBrackets(),
			...((props.lua ?? true) ? luaExtensions() : []),
			rectangularSelection(),
			crosshairCursor(),
			highlightActiveLine(),
			highlightSelectionMatches(),
			astralTheme,
			marksField,
			liveValues((line) => props.onEarlierValues?.(line) ?? Promise.resolve([])),
			wrapping.of([]),
			vimKeys.of([]),
			keymap.of([
				...sharedHistory(),
				{ key: 'Alt-z', run: toggleWrap },
				{ key: 'Mod-/', run: toggleComment },
				...closeBracketsKeymap,
				...defaultKeymap,
				...searchKeymap,
				...historyKeymap,
				...foldKeymap,
				...completionKeymap,
				indentWithTab,
			]),
			EditorView.contentAttributes.of({ 'aria-label': 'Plugin source' }),
			EditorView.updateListener.of((update) => {
				if (update.docChanged && !syncing) {
					props.onInput?.(update.state.doc.toString());
				}
			}),
		];
	}

	createEffect(
		() => [view(), props.vim ?? false] as const,
		([current, enabled]) => {
			vimWanted = enabled;

			if (!current) {
				return;
			}

			if (!enabled) {
				current.dispatch({ effects: vimKeys.reconfigure([]) });
				return;
			}

			void import('@replit/codemirror-vim').then(({ vim }) => {
				if (vimWanted) {
					current.dispatch({ effects: vimKeys.reconfigure(Prec.highest(vim())) });
				}
			});
		},
	);

	createEffect(
		() => [view(), props.value] as const,
		([current, value]) => {
			if (!current || current.state.doc.toString() === value) {
				return;
			}

			syncing = true;
			write(current, value);
			syncing = false;
		},
	);

	createEffect(
		() =>
			[
				view(),
				props.problems.map((problem) => ({ ...problem })),
				[...(props.breakpoints ?? [])],
				props.pausedLine,
				props.heat ?? new Map<number, number>(),
			] as const,
		([current, problems, breakpoints, paused, heat]) => {
			if (!current) {
				return;
			}

			current.dispatch(setDiagnostics(current.state, diagnostics(current, problems)), {
				effects: setMarks.of({ problems, breakpoints, paused, heat }),
			});

			if (paused !== undefined && paused <= current.state.doc.lines) {
				current.dispatch({
					effects: EditorView.scrollIntoView(current.state.doc.line(paused).from, {
						y: 'nearest',
					}),
				});
			}
		},
	);

	createEffect(
		() => [view(), { ...props.files }] as const,
		([current, files]) => {
			if (current) {
				openBeside(current, files);
			}
		},
	);

	createEffect(
		() => [view(), props.values] as const,
		([current, values]) => {
			current?.dispatch({ effects: setLiveValues.of(values ?? new Map()) });
		},
	);

	createEffect(
		() => [view(), props.unran] as const,
		([current, unran]) => {
			current?.dispatch({ effects: setUnran.of(unran ?? { lines: [], functions: [] }) });
		},
	);

	onSettled(() => {
		host.addEventListener('keydown', keydown, true);
		props.controls?.({ replace, reveal, insert });

		const editor = new EditorView({
			parent: host,
			state: EditorState.create({ doc: props.value, extensions: extensions() }),
		});

		setView(editor);

		return () => {
			host.removeEventListener('keydown', keydown, true);
			editor.destroy();
		};
	});

	return (
		<EditorMenu
			editor={() => view()}
			onFormat={() => props.onFormat?.()}
			onChangeFiles={(files, label) => props.onChangeFiles?.(files, label)}
			ref={(element) => (host = element)}
			class='code-editor'
		/>
	);
}
