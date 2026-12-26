import { expect, mock, test } from 'bun:test';

import type { Wire } from '~/studio/co-edit/wire';

import { openStudio } from '../open-studio';
import { linkedWires, settled } from './linked-channels';

let wires: [Wire, Wire];

mock.module('~/studio/co-edit/peer', () => ({
	hostCoEdit: async () => wires[0],
	joinCoEdit: async () => wires[1],
}));

function studioWith(name: string, source: string) {
	const studio = openStudio();
	const { projects } = studio.workspace;
	const project = projects.home().id;
	const addon = projects.addAddon(project, { kind: 'plugin', name, source });

	return { ...studio, open: { project, addon: addon?.id ?? '' } };
}

async function together(again?: () => Promise<[Wire, Wire]>) {
	wires = linkedWires(again);

	const host = studioWith('Greeter', 'one\ntwo\n');
	const guest = studioWith('Mine', 'my own work');

	await host.workspace.openAddon(host.open);
	await guest.workspace.openAddon(guest.open);
	host.session.editedText('one host\ntwo\n');
	guest.session.editedText('my own unsaved work');

	await Promise.all([
		host.session.hostCoEdit(host.workspace.title, () => undefined),
		guest.workspace.joinCoEdit('CODE'),
	]);
	await settled();

	return { host, guest };
}

test('joining opens the shared plugin as a copy and leaves the open one alone', async () => {
	const { guest } = await together();
	const { projects } = guest.workspace;

	expect(guest.workspace.title).toBe('Greeter');
	expect(guest.session.source).toBe('one host\ntwo\n');
	expect(projects.find(guest.open)?.source).toBe('my own unsaved work');
	expect(projects.currentProject?.addons.map(({ name }) => name)).toEqual(['Mine', 'Greeter']);
});

test("each studio undoes its own edits and keeps the other's", async () => {
	const { host, guest } = await together();

	guest.session.editedText('one host\ntwo guest\n');
	await settled();
	expect(host.session.source).toBe('one host\ntwo guest\n');
	expect(host.session.edits.past).toHaveLength(1);

	host.session.undo();
	await settled();
	expect(host.session.source).toBe('one\ntwo guest\n');
	expect(guest.session.source).toBe('one\ntwo guest\n');

	host.session.redo();
	guest.session.undo();
	await settled();
	expect(host.session.source).toBe('one host\ntwo\n');

	guest.session.stopCoEdit();
	host.session.undo();
	expect(host.session.source).toBe('one\ntwo\n');
});

test('opening another addon ends the session instead of sending it over', async () => {
	const { host, guest } = await together();

	await guest.workspace.openAddon(guest.open);
	await settled();

	expect(guest.session.coEditing).toBe(false);
	expect(host.session.coEditing).toBe(false);
	expect(host.session.source).toBe('one host\ntwo\n');
});

test('opening a theme ends the session too', async () => {
	const { host, guest } = await together();
	const theme = guest.workspace.projects.addAddon(guest.open.project, {
		kind: 'theme',
		name: 'Night',
		source: '{}',
	});

	await guest.workspace.openAddon({ ...guest.open, addon: theme?.id ?? '' });
	await settled();

	expect(host.session.coEditing).toBe(false);
	expect(host.session.source).toBe('one host\ntwo\n');
});

test('a file larger than one message arrives whole', async () => {
	const { host, guest } = await together();
	const large = Array.from({ length: 20_000 }, (_, line) => `local value_${line}`).join('\n');

	host.session.editedText(large);
	await settled();

	expect(guest.session.source).toBe(large);
});

test('both keep typing through a lost connection and meet again', async () => {
	let found: (wires: [Wire, Wire]) => void = () => undefined;
	const later = new Promise<[Wire, Wire]>((resolve) => (found = resolve));
	const { host, guest } = await together(() => later);

	wires[0].lose();
	host.session.editedText('one host\ntwo\nthree\n');
	guest.session.editedText('zero\none host\ntwo\n');
	await settled();
	expect(host.session.coEditing).toBe(true);
	expect(guest.session.source).toBe('zero\none host\ntwo\n');

	found(linkedWires());
	await settled();
	expect(host.session.source).toBe('zero\none host\ntwo\nthree\n');
	expect(guest.session.source).toBe(host.session.source);

	host.session.stopCoEdit();
	await settled();
	expect(guest.session.coEditing).toBe(false);
});
