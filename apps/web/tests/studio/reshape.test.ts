import { expect, test } from 'bun:test';

import { reshapesIn } from '../../src/studio/editor/reshape';

const FOLDER = 'file:///studio/editor-1/';
const FILES = { 'main.lua': 'local a = 1\nprint(a)\n', 'lib/b.lua': 'return {}\n' };

function range(line: number, from: number, to: number) {
	return { start: { line, character: from }, end: { line, character: to } };
}

test('gives every changed file its new text', () => {
	const [change] = reshapesIn(
		[
			{
				title: 'Move',
				edit: {
					documentChanges: [
						{ kind: 'create', uri: `${FOLDER}lib/c.lua` },
						{
							textDocument: { uri: `${FOLDER}lib/c.lua`, version: null },
							edits: [{ range: range(0, 0, 0), newText: 'return 1\n' }],
						},
						{
							textDocument: { uri: `${FOLDER}main.lua`, version: null },
							edits: [
								{ range: range(0, 10, 11), newText: '2' },
								{ range: range(1, 6, 7), newText: 'c' },
							],
						},
					],
				},
			},
		],
		FOLDER,
		FILES,
	);

	expect(change?.files).toEqual({
		'lib/c.lua': 'return 1\n',
		'main.lua': 'local a = 2\nprint(c)\n',
	});
	expect(change?.reason).toBeUndefined();
});

test('keeps the reason and the place of the new name', () => {
	const changes = reshapesIn(
		[
			{ title: 'Inline', disabled: { reason: 'it is used 2 times' } },
			{
				title: 'Name',
				edit: { changes: { [`${FOLDER}main.lua`]: [] } },
				command: { arguments: [`${FOLDER}main.lua`, { line: 1, character: 6 }] },
			},
		],
		FOLDER,
		FILES,
	);

	expect(changes.map(({ reason, name }) => ({ reason, name }))).toEqual([
		{ reason: 'it is used 2 times', name: undefined },
		{ reason: undefined, name: { line: 1, character: 6 } },
	]);
});
