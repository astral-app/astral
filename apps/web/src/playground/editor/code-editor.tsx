import './editor.css';

import { createEffect, createSignal, onSettled } from 'solid-js';
import { matchesKeyboardEvent } from '@tanstack/solid-hotkeys';
import type * as Monaco from 'monaco-editor/editor/editor.api';

import type { ApiEntry, Problem } from '~/playground/engine/tools';
import { KEYS } from '~/playground/keys';

import { EditorMenu } from './context-menu';

type Api = typeof Monaco;
type Editor = Monaco.editor.IStandaloneCodeEditor;
type Loaded = { monaco: Api; editor: Editor; model: Monaco.editor.ITextModel };

const APP_KEYS = Object.values(KEYS);

/** What the page can do to the editor from outside: replace its text keeping the caret, or jump to a line. */
export type EditorApi = {
	replace(text: string): void;
	reveal(line: number): void;
	insert(text: string): void;
};

export type CodeEditorProps = {
	value: string;
	entries: Map<string, ApiEntry>;
	problems: Problem[];
	onInput?: (value: string) => void;
	onRun?: () => void;
	onFormat?: () => void;
	controls?: (api: EditorApi) => void;
	breakpoints?: number[];
	pausedLine?: number;
	onToggleBreakpoint?: (line: number) => void;
};

function severityOf(monaco: Api, problem: Problem) {
	const { MarkerSeverity } = monaco;

	return {
		error: MarkerSeverity.Error,
		warning: MarkerSeverity.Warning,
		info: MarkerSeverity.Info,
	}[problem.severity];
}

function markers(loaded: Loaded, problems: Problem[]): Monaco.editor.IMarkerData[] {
	const { model } = loaded;

	return problems.map((problem) => {
		const line = Math.min(Math.max(1, problem.line), model.getLineCount());
		const word = problem.column
			? model.getWordAtPosition({ lineNumber: line, column: problem.column })
			: null;

		return {
			severity: severityOf(loaded.monaco, problem),
			message: problem.message,
			source: 'astral',
			startLineNumber: line,
			endLineNumber: line,
			startColumn:
				word?.startColumn ??
				(problem.column || model.getLineFirstNonWhitespaceColumn(line) || 1),
			endColumn:
				word?.endColumn ??
				(problem.column ? problem.column + 1 : model.getLineMaxColumn(line)),
		};
	});
}

// The gutter and line wash for each line's first problem, as the playground has always shown them.
function lineMarks(loaded: Loaded, problems: Problem[]): Monaco.editor.IModelDeltaDecoration[] {
	const seen = new Set<number>();
	const marks: Monaco.editor.IModelDeltaDecoration[] = [];

	for (const problem of problems) {
		const line = Math.min(Math.max(1, problem.line), loaded.model.getLineCount());

		if (seen.has(line)) {
			continue;
		}

		seen.add(line);
		marks.push({
			range: new loaded.monaco.Range(line, 1, line, 1),
			options: {
				isWholeLine: true,
				className: problem.severity === 'info' ? undefined : `pg-mark-${problem.severity}`,
				lineNumberClassName: `pg-line-${problem.severity}`,
			},
		});
	}

	return marks;
}

function debugMarks(
	loaded: Loaded,
	breakpoints: readonly number[],
	pausedLine: number | undefined,
): Monaco.editor.IModelDeltaDecoration[] {
	const last = loaded.model.getLineCount();
	const marks: Monaco.editor.IModelDeltaDecoration[] = breakpoints
		.filter((line) => line <= last)
		.map((line) => ({
			range: new loaded.monaco.Range(line, 1, line, 1),
			options: { glyphMarginClassName: 'pg-breakpoint' },
		}));

	if (pausedLine !== undefined && pausedLine <= last) {
		marks.push({
			range: new loaded.monaco.Range(pausedLine, 1, pausedLine, 1),
			options: {
				isWholeLine: true,
				className: 'pg-paused-line',
				glyphMarginClassName: 'pg-paused',
			},
		});
	}

	return marks;
}

/**
 * The Pluto code editor: Monaco with astral's theme, SDK completions and hovers, and live problem markers.
 * @param props The source, SDK entries, problems and the run and format shortcuts.
 * @returns The editor.
 */
export function CodeEditor(props: CodeEditorProps) {
	let host!: HTMLDivElement;
	let syncing = false;
	const [loaded, setLoaded] = createSignal<Loaded | undefined>(undefined, { ownedWrite: true });

	// Replaces only the changed span, then puts the cursors and scroll back, so undo and the caret survive.
	function write(current: Loaded, text: string) {
		const { editor, model, monaco } = current;
		const old = model.getValue();

		if (old === text) {
			return;
		}

		let start = 0;
		let end = 0;
		const shortest = Math.min(old.length, text.length);

		while (start < shortest && old[start] === text[start]) start += 1;

		while (end < shortest - start && old[old.length - 1 - end] === text[text.length - 1 - end])
			end += 1;

		const view = editor.saveViewState();
		const range = monaco.Range.fromPositions(
			model.getPositionAt(start),
			model.getPositionAt(old.length - end),
		);

		editor.pushUndoStop();
		editor.executeEdits('astral', [{ range, text: text.slice(start, text.length - end) }]);
		editor.pushUndoStop();

		if (view) {
			editor.restoreViewState(view);
		}
	}

	function replace(text: string) {
		const current = loaded();

		if (current) {
			write(current, text);
		} else {
			props.onInput?.(text);
		}
	}

	function insert(text: string) {
		const current = loaded();

		if (!current) {
			return;
		}

		const { editor } = current;
		const selection = editor.getSelection();

		if (!selection) {
			return;
		}

		editor.pushUndoStop();
		editor.executeEdits('astral', [{ range: selection, text, forceMoveMarkers: true }]);
		editor.pushUndoStop();
		editor.focus();
	}

	function reveal(line: number) {
		const current = loaded();

		if (!current) {
			return;
		}

		const { editor, model, monaco } = current;
		const target = Math.min(Math.max(1, line), model.getLineCount());
		const first = model.getLineFirstNonWhitespaceColumn(target) || 1;

		editor.setSelection(
			new monaco.Range(target, first, target, model.getLineMaxColumn(target)),
		);
		editor.revealLineInCenterIfOutsideViewport(target);
		editor.focus();
	}

	// Monaco handles keys before the page does; the playground's own shortcuts go to the page instead.
	function keydown(event: KeyboardEvent) {
		// Monaco takes Shift+F10 for its own menu, which is off; open the site's like the menu key does.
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

	createEffect(
		() => [loaded(), props.value] as const,
		([current, value]) => {
			if (!current || current.model.getValue() === value) {
				return;
			}

			syncing = true;
			write(current, value);
			syncing = false;
		},
	);

	createEffect(
		() => [loaded(), props.problems.map((problem) => ({ ...problem }))] as const,
		([current, problems]) => {
			if (!current) {
				return;
			}

			current.monaco.editor.setModelMarkers(
				current.model,
				'astral',
				markers(current, problems),
			);
			const marks = current.editor.createDecorationsCollection(lineMarks(current, problems));

			return () => marks.clear();
		},
	);

	createEffect(
		() => [loaded(), [...(props.breakpoints ?? [])], props.pausedLine] as const,
		([current, breakpoints, pausedLine]) => {
			if (!current) {
				return;
			}

			const marks = current.editor.createDecorationsCollection(
				debugMarks(current, breakpoints, pausedLine),
			);

			if (pausedLine !== undefined) {
				current.editor.revealLineInCenterIfOutsideViewport(pausedLine);
			}

			return () => marks.clear();
		},
	);

	onSettled(() => {
		let disposed = false;
		let editor: Editor | undefined;

		host.addEventListener('keydown', keydown, true);
		props.controls?.({ replace, reveal, insert });

		void import('./monaco').then(({ monaco, createEditor }) => {
			if (disposed) {
				return;
			}

			editor = createEditor(host, { value: props.value, entries: () => props.entries });
			const model = editor.getModel();

			if (!model) {
				return;
			}

			editor.updateOptions({ glyphMargin: Boolean(props.onToggleBreakpoint) });
			editor.onMouseDown((event) => {
				const line = event.target.position?.lineNumber;

				if (
					line !== undefined &&
					event.target.type === monaco.editor.MouseTargetType.GUTTER_GLYPH_MARGIN
				) {
					props.onToggleBreakpoint?.(line);
				}
			});
			editor.onDidChangeModelContent(() => {
				if (!syncing) {
					props.onInput?.(model.getValue());
				}
			});
			setLoaded({ monaco, editor, model });
		});

		return () => {
			disposed = true;
			host.removeEventListener('keydown', keydown, true);
			editor?.getModel()?.dispose();
			editor?.dispose();
		};
	});

	return (
		<EditorMenu
			editor={() => loaded()?.editor}
			ref={(element) => (host = element)}
			class='code-editor'
		/>
	);
}
