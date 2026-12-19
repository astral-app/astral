import { describe, expect, test } from 'bun:test';

import {
	cellText,
	newCell,
	pluginSource,
	readAnswer,
	savedCells,
	savedText,
	tableColumns,
} from '~/studio/notebook/notebook-cells';

describe('notebook cells', () => {
	test('answers read as values or errors', () => {
		expect(readAnswer('[{"type":"number","text":"42"}]')).toEqual({
			values: [{ type: 'number', text: '42' }],
			error: null,
		});
		expect(readAnswer('error: [string "eval"]:1: boom')).toEqual({
			values: [],
			error: '[string "eval"]:1: boom',
		});
		expect(readAnswer('not json').error).toStartWith('Unreadable answer');
		expect(readAnswer('[{"nope":1}]').error).toStartWith('Unreadable answer');
	});

	test('lists of rows that share keys become tables', () => {
		const row = (id: string, name: string) => ({
			type: 'table',
			text: 'table',
			entries: [
				['id', { type: 'string', text: id }],
				['name', { type: 'string', text: name }],
			] as [string, { type: string; text: string }][],
		});
		const rows = {
			type: 'table',
			text: 'table',
			entries: [
				['1', row('1', 'a')],
				['2', row('2', 'b')],
			] as [string, ReturnType<typeof row>][],
		};

		expect(tableColumns(rows)).toEqual(['id', 'name']);
		expect(cellText(rows.entries[1][1], 'name')).toBe('b');
		expect(cellText(rows.entries[1][1], 'missing')).toBe('');
		expect(
			tableColumns({ type: 'table', text: 'table', entries: [['1', row('1', 'a')]] }),
		).toBeUndefined();
	});

	test('export keeps the kept cells in order and saving drops runs', () => {
		const first = newCell('local count = 1');
		const scratch = { ...newCell('print(count)'), kept: false };
		const last = newCell('astral.ui.toast("hi")  ');

		expect(pluginSource([first, scratch, last, newCell('   ')])).toBe(
			'local count = 1\n\nastral.ui.toast("hi")\n',
		);
		expect(pluginSource([scratch])).toBe('');

		const restored = savedCells(savedText([first, scratch]));
		expect(restored.map(({ code, kept }) => [code, kept])).toEqual([
			['local count = 1', true],
			['print(count)', false],
		]);
		expect(restored.every((cell) => cell.run === null)).toBe(true);
		expect(savedCells(null)).toHaveLength(1);
		expect(savedCells('{broken')).toHaveLength(1);
	});
});
