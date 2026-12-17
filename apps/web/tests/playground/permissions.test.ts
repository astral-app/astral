import { expect, test } from 'bun:test';

import { permissionsFor } from '~/playground/permissions';

const MAP = new Map([
	['astral.Event.AppMemoryWarning', 'events.lifecycle'],
	['astral.storage', 'storage'],
]);

test('an event named in a string needs its permission', () => {
	expect(permissionsFor("astral.events.on('app.memory_warning', print)", MAP)).toEqual([
		'events.lifecycle',
	]);
	expect(permissionsFor("print('app.unknown', 'storage')", MAP)).toEqual([]);
	expect(permissionsFor('astral.storage.get("a")', MAP)).toEqual(['storage']);
});
