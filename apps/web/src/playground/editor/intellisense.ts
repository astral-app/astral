import type * as Monaco from 'monaco-editor/editor/editor.api';

import { format, type ApiEntry } from '~/playground/engine/tools';

import { PLUTO, candidates, prefixAt, type Candidate } from './language';

type Api = typeof Monaco;
type Entries = () => Map<string, ApiEntry>;
type Call = { path: string; argument: number };

const FUNCTION_DECLARATION = /^\s*(?:local\s+)?(?:fn|function)\s+([A-Za-z_][\w.:]*)\s*\(/;

function params(entry: ApiEntry): string[] {
	const inner = entry.detail.replace(/^\(|\)$/g, '').trim();

	return inner ? inner.split(',').map((name) => name.trim()) : [];
}

function signature(entry: ApiEntry): string {
	return entry.kind === 'function' ? `${entry.path}${entry.detail}` : entry.path;
}

function hoverText(entry: ApiEntry): Monaco.IMarkdownString[] {
	const parts = [{ value: `\`\`\`${PLUTO}\n${signature(entry)}\n\`\`\`` }];

	if (entry.doc) {
		parts.push({ value: entry.doc });
	}

	return parts;
}

function snippet(item: Candidate): string {
	const names = params(item);

	if (names.length === 0) {
		return `${item.name}()`;
	}

	return `${item.name}(${names.map((name, index) => `\${${index + 1}:${name}}`).join(', ')})`;
}

function kindOf(monaco: Api, item: Candidate) {
	const kinds = monaco.languages.CompletionItemKind;

	if (item.detail === 'keyword') {
		return kinds.Keyword;
	}

	return {
		function: kinds.Function,
		enum: kinds.Enum,
		table: kinds.Module,
		value: item.detail === 'global' ? kinds.Variable : kinds.Constant,
	}[item.kind];
}

// The dotted path under the cursor, cut after the hovered segment: hovering `ui` in `astral.ui.dialog` gives `astral.ui`.
function pathAt(line: string, column: number): { path: string; start: number; end: number } | null {
	for (const match of line.matchAll(/[A-Za-z_][\w.]*/g)) {
		const start = match.index + 1;
		const end = start + match[0].length;

		if (column < start || column > end) {
			continue;
		}

		const segmentEnd = line.slice(column - 1).match(/^\w*/)?.[0].length ?? 0;
		const path = line.slice(start - 1, column - 1 + segmentEnd).replace(/\.$/, '');

		return { path, start, end: column + segmentEnd };
	}

	return null;
}

// Finds the call the caret sits in: the unclosed `(` before it, the path before that, and the argument index.
function callAt(text: string): Call | null {
	let depth = 0;
	let argument = 0;

	for (let index = text.length - 1; index >= 0; index -= 1) {
		const character = text[index];

		if (character === ')' || character === ']' || character === '}') {
			depth += 1;
		} else if (character === '(' || character === '[' || character === '{') {
			if (depth === 0) {
				if (character !== '(') {
					return null;
				}

				const path = text
					.slice(0, index)
					.match(/[A-Za-z_][\w.]*\s*$/)?.[0]
					.trim();

				return path ? { path, argument } : null;
			}

			depth -= 1;
		} else if (character === ',' && depth === 0) {
			argument += 1;
		} else if (
			character === '\n' &&
			depth === 0 &&
			/\b(?:end|then|do)\s*$/.test(text.slice(0, index))
		) {
			return null;
		}
	}

	return null;
}

/**
 * Registers Pluto completions, hovers, signature help, outline and formatting against the SDK.
 * @param monaco The Monaco API.
 * @param entries Reads the SDK's current entries.
 */
export function registerIntellisense(monaco: Api, entries: Entries) {
	const { languages } = monaco;

	languages.registerCompletionItemProvider(PLUTO, {
		triggerCharacters: ['.'],
		provideCompletionItems(model, position) {
			const before = model.getLineContent(position.lineNumber).slice(0, position.column - 1);
			const prefix = prefixAt(before);
			const partial = prefix.slice(prefix.lastIndexOf('.') + 1);
			const range = new monaco.Range(
				position.lineNumber,
				position.column - partial.length,
				position.lineNumber,
				position.column,
			);
			const suggestions = candidates(entries(), prefix).map((item) => ({
				label: {
					label: item.name,
					detail: item.kind === 'function' ? item.detail : undefined,
				},
				kind: kindOf(monaco, item),
				detail:
					item.detail === 'keyword' || item.detail === 'global'
						? item.detail
						: signature(item),
				documentation: item.doc ? { value: item.doc } : undefined,
				insertText: item.kind === 'function' ? snippet(item) : item.name,
				insertTextRules:
					item.kind === 'function'
						? languages.CompletionItemInsertTextRule.InsertAsSnippet
						: undefined,
				range,
			}));

			return { suggestions, incomplete: false };
		},
	});

	languages.registerHoverProvider(PLUTO, {
		provideHover(model, position) {
			const found = pathAt(model.getLineContent(position.lineNumber), position.column);
			const entry = found && entries().get(found.path);

			if (!found || !entry) {
				return null;
			}

			return {
				contents: hoverText(entry),
				range: new monaco.Range(
					position.lineNumber,
					found.start,
					position.lineNumber,
					found.end,
				),
			};
		},
	});

	languages.registerSignatureHelpProvider(PLUTO, {
		signatureHelpTriggerCharacters: ['(', ','],
		signatureHelpRetriggerCharacters: [','],
		provideSignatureHelp(model, position) {
			const text = model.getValueInRange(
				new monaco.Range(
					Math.max(1, position.lineNumber - 20),
					1,
					position.lineNumber,
					position.column,
				),
			);
			const call = callAt(text);
			const entry = call && entries().get(call.path);

			if (!call || !entry || entry.kind !== 'function') {
				return null;
			}

			return {
				value: {
					signatures: [
						{
							label: signature(entry),
							documentation: entry.doc ? { value: entry.doc } : undefined,
							parameters: params(entry).map((label) => ({ label })),
						},
					],
					activeSignature: 0,
					activeParameter: call.argument,
				},
				dispose() {},
			};
		},
	});

	languages.registerDocumentSymbolProvider(PLUTO, {
		provideDocumentSymbols(model) {
			const symbols: Monaco.languages.DocumentSymbol[] = [];

			for (let line = 1; line <= model.getLineCount(); line += 1) {
				const name = FUNCTION_DECLARATION.exec(model.getLineContent(line))?.[1];

				if (name) {
					const range = new monaco.Range(line, 1, line, model.getLineMaxColumn(line));

					symbols.push({
						name,
						detail: '',
						kind: languages.SymbolKind.Function,
						tags: [],
						range,
						selectionRange: range,
					});
				}
			}

			return symbols;
		},
	});

	languages.registerDocumentFormattingEditProvider(PLUTO, {
		displayName: 'astral',
		provideDocumentFormattingEdits(model) {
			const text = model.getValue();
			const formatted = format(text);

			return formatted === text
				? []
				: [{ range: model.getFullModelRange(), text: formatted }];
		},
	});
}
