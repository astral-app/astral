import { expect, test } from 'bun:test';

import { History, versionText } from '~/studio/workspace/history';

const theme = { id: 'a', name: 'Night' };

test('another choice of parts is another version of a bundle', () => {
	const history = new History();

	history.record('b', { source: 'x', parts: { theme } }, true);
	history.record('b', { source: 'x', parts: { theme } }, true);
	history.record('b', { source: 'x', parts: { theme: { ...theme, id: 'c' } } }, true);
	history.record('b', { source: 'x', parts: {} }, true);

	expect(history.versions('b').map(({ parts }) => parts?.theme?.id)).toEqual([
		undefined,
		'c',
		'a',
	]);
});

test('a version of a bundle lists its parts by name', () => {
	expect(versionText({ source: 'x', parts: { theme } })).toBe('x\ntheme: Night');
	expect(versionText({ source: 'x' })).toBe('x');
});
