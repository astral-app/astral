import { expect, test } from 'bun:test';

import { SharedFiles } from '~/studio/co-edit/shared-files';
import { offerFiles, startCoEdit, takeFiles } from '~/studio/co-edit/sync';
import type { PluginFiles } from '~/studio/workspace/plugin-files';

import { linkedWires, settled } from './linked-channels';

async function pair(...states: PluginFiles[]) {
	const [left, right] = linkedWires();
	const { shared: host, depths } = await SharedFiles.of('Greeter', () => states);

	offerFiles(left, host);

	const guest = await takeFiles(right);
	const options = { apply: () => undefined, ended: () => undefined };

	startCoEdit(left, host, options);
	startCoEdit(right, guest, options);

	return { host, guest, depths };
}

test('files added, edited and deleted in one studio reach the other', async () => {
	const { host, guest } = await pair({ 'main.lua': 'print(1)', 'lib/a.lua': 'return 1' });

	expect(guest.name).toBe('Greeter');
	expect(guest.read()).toEqual({ 'main.lua': 'print(1)', 'lib/a.lua': 'return 1' });

	guest.write({ ...guest.read(), 'lib/a.lua': 'return 2', 'lib/b.lua': 'return 3' });
	await settled();
	expect(host.read()).toEqual(guest.read());

	host.write({ 'main.lua': 'print(1)', 'lib/b.lua': 'return 3' });
	await settled();
	expect(guest.read()).toEqual({ 'main.lua': 'print(1)', 'lib/b.lua': 'return 3' });
});

test("undo takes back a studio's own edits and leaves the other's", async () => {
	const { host, guest } = await pair({ 'main.lua': 'one\ntwo\n' });

	host.write({ 'main.lua': 'one host\ntwo\n' });
	await settled();
	guest.write({ 'main.lua': 'one host\ntwo guest\n' });
	await settled();
	host.write({ 'main.lua': 'one host!\ntwo guest\n' });
	await settled();
	expect([host.depth, guest.depth]).toEqual([2, 1]);

	host.travel(0);
	await settled();
	expect(host.read()['main.lua']).toBe('one\ntwo guest\n');
	expect(guest.read()).toEqual(host.read());

	guest.travel(0);
	host.travel(2);
	await settled();
	expect(host.read()['main.lua']).toBe('one host!\ntwo\n');
	expect(guest.read()).toEqual(host.read());
});

test('what was changed before sharing can still be undone beside the other studio', async () => {
	const { host, guest, depths } = await pair(
		{ 'main.lua': 'a\nb\n' },
		{ 'main.lua': 'a1\nb\n' },
		{ 'main.lua': 'a1\nb\n' },
		{ 'main.lua': 'a1\nb\n', 'lib/x.lua': 'return 1' },
	);

	expect(depths).toEqual([0, 1, 1, 2]);
	guest.write({ ...guest.read(), 'main.lua': 'a1\nb guest\n' });
	await settled();
	host.travel(0);
	await settled();
	expect(host.read()).toEqual({ 'main.lua': 'a\nb guest\n' });
	expect(guest.read()).toEqual(host.read());
});

test('the studio that joins gets none of the text deleted before', async () => {
	const { shared } = await SharedFiles.of('Greeter', () => [
		{ 'main.lua': 'local token = "swordfish"' },
		{ 'main.lua': 'print(1)' },
	]);

	expect(new TextDecoder('latin1').decode(shared.snapshot())).not.toContain('swordfish');
});

test('edits that arrive while the joined plugin opens are kept for later', async () => {
	const [left, right] = linkedWires();
	const { shared: host } = await SharedFiles.of('Greeter', () => [{ 'main.lua': 'a' }]);

	offerFiles(left, host);
	startCoEdit(left, host, { apply: () => undefined, ended: () => undefined });

	const guest = await takeFiles(right);

	host.write({ 'main.lua': 'ab' });
	await settled();
	expect(guest.read()['main.lua']).toBe('a');

	const shown: string[] = [];

	startCoEdit(right, guest, {
		apply: (files) => shown.push(files['main.lua']),
		ended: () => undefined,
	});
	expect(shown).toEqual(['ab']);
});

const SPROUT = { name: 'assets/sprout.png', bytes: new Uint8Array([1, 2, 3]) };
const DING = { name: 'ding.mp3', bytes: new Uint8Array([4, 5]) };

test('pictures reach the other studio while two edit together', async () => {
	const { shared: host } = await SharedFiles.of(
		'Sprout',
		() => [{ 'main.lua': 'a' }, { 'main.lua': 'a' }],
		() => [[], [SPROUT]],
	);
	const guest = await SharedFiles.from(host.snapshot());

	host.onEdit((bytes) => guest.take(bytes));
	guest.onEdit((bytes) => host.take(bytes));
	expect(guest.readMedia()).toEqual([SPROUT]);
	expect(guest.readMedia()).toBe(guest.readMedia());

	guest.write(guest.read(), [SPROUT, DING]);
	expect(guest.depth).toBe(1);
	await Promise.resolve();
	expect(host.readMedia()).toEqual([SPROUT, DING]);

	guest.travel(0);
	await Promise.resolve();
	expect(host.readMedia()).toEqual([SPROUT]);
});
