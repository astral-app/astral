import { expect, test } from 'bun:test';

import type { JsonObject } from '~/json';
import { checkIn, type CheckingEngine } from '~/studio/engine/checking';

type Call = { name: string; input: JsonObject };

function engineAnswering(answers: Record<string, unknown>, printed: string[] = []) {
	const calls: Call[] = [];
	const tool = (name: string, input: JsonObject) => {
		calls.push({ name, input });

		const answer = answers[name];

		if (answer instanceof Error) {
			throw answer;
		}

		return name === 'language_server'
			? [{ jsonrpc: '2.0', id: input.id, result: input.id ? answer : undefined }]
			: answer;
	};

	return {
		calls,
		engine: { tool, takePrinted: () => printed.splice(0) } as unknown as CheckingEngine,
	};
}

const KNOWN = { entries: [], literals: [] };
const PROBLEM = { line: 2, severity: 'warning', message: 'Use fn' };

test('problems name the fixes the language server offers for them', () => {
	const { engine } = engineAnswering(
		{
			bytecode: { source: 1, bytecode: 2 },
			lint: [PROBLEM, { ...PROBLEM, message: 'Other' }],
			language_server: [
				{ title: 'Change to fn', diagnostics: [{ message: 'Use fn' }] },
				{ title: 'Change to fn', diagnostics: [{ message: 'Use fn' }] },
			],
		},
		['Pluto warning: unused', '  at main.lua'],
	);
	const { problems, warnings, cost } = checkIn(engine, 'x', KNOWN, null);

	expect(problems.map(({ fixes }) => fixes)).toEqual([['Change to fn'], undefined]);
	expect(warnings).toEqual([]);
	expect(cost).toMatchObject({ source: 1, bytecode: 2 });
});

test('why a file does not compile goes before why its last run failed', () => {
	const failing = engineAnswering({ bytecode: new Error('line 1: oops'), lint: [] });
	const compiling = engineAnswering({ bytecode: {}, lint: [] });

	checkIn(failing.engine, 'x', KNOWN, 'crashed');
	checkIn(compiling.engine, 'x', KNOWN, 'crashed');
	expect(failing.calls.at(-1)?.input.error).toBe('line 1: oops');
	expect(compiling.calls.at(-1)?.input.error).toBe('crashed');
});

test('the other files of a plugin are open while one is checked', () => {
	const { engine, calls } = engineAnswering({
		bytecode: {},
		lint: [{ line: 1, severity: 'warning', message: 'oops' }],
		language_server: [],
	});

	checkIn(engine, 'x', KNOWN, null, { 'lib/users.lua': 'return {}' });

	const opened = calls
		.map(({ input }) => input)
		.filter(({ method }) => method === 'textDocument/didOpen')
		.map(({ params }) => (params as { textDocument: { uri: string } }).textDocument.uri);

	expect(opened).toEqual([
		'file:///studio/checked/manifest.toml',
		'file:///studio/checked/lib/users.lua',
		'file:///studio/checked/main.lua',
	]);
	expect(calls.find(({ name }) => name === 'lint')?.input.files).toEqual({
		'lib/users.lua': 'return {}',
	});
});
