import { describe, expect, test } from 'bun:test';

import { readDataPackage, wantedPath } from '~/studio/sim/data-package';

type Entry = { name: string; text: string; deflate?: boolean };

async function packed(
	raw: Uint8Array<ArrayBuffer>,
	deflate: boolean,
): Promise<Uint8Array<ArrayBuffer>> {
	if (!deflate) {
		return raw;
	}

	const stream = new Blob([raw]).stream().pipeThrough(new CompressionStream('deflate-raw'));

	return new Uint8Array(await new Response(stream).arrayBuffer());
}

async function zipOf(entries: Entry[]): Promise<Blob> {
	const encoder = new TextEncoder();
	const locals: BlobPart[] = [];
	const centrals: BlobPart[] = [];
	let offset = 0;
	let directorySize = 0;

	for (const { name, text, deflate = false } of entries) {
		const raw = encoder.encode(text);
		const data = await packed(raw, deflate);
		const nameBytes = encoder.encode(name);
		const method = deflate ? 8 : 0;
		const local = new DataView(new ArrayBuffer(30));
		local.setUint32(0, 0x04034b50, true);
		local.setUint16(8, method, true);
		local.setUint32(18, data.length, true);
		local.setUint32(22, raw.length, true);
		local.setUint16(26, nameBytes.length, true);
		const central = new DataView(new ArrayBuffer(46));
		central.setUint32(0, 0x02014b50, true);
		central.setUint16(10, method, true);
		central.setUint32(20, data.length, true);
		central.setUint32(24, raw.length, true);
		central.setUint16(28, nameBytes.length, true);
		central.setUint32(42, offset, true);
		locals.push(local, nameBytes, data);
		centrals.push(central, nameBytes);
		offset += 30 + nameBytes.length + data.length;
		directorySize += 46 + nameBytes.length;
	}

	const end = new DataView(new ArrayBuffer(22));
	end.setUint32(0, 0x06054b50, true);
	end.setUint16(8, entries.length, true);
	end.setUint16(10, entries.length, true);
	end.setUint32(12, directorySize, true);
	end.setUint32(16, offset, true);

	return new Blob([...locals, ...centrals, end]);
}

describe('data package', () => {
	test('only account, server and message files are read, under lowercased paths', () => {
		expect(wantedPath('package/Account/user.json')).toBe('account/user.json');
		expect(wantedPath('Messages/c123/messages.csv')).toBe('messages/c123/messages.csv');
		expect(wantedPath('Servers/9/guild.json')).toBe('servers/9/guild.json');
		expect(wantedPath('Account/avatar.png')).toBeUndefined();
		expect(wantedPath('Activity/analytics/events-2024.json')).toBeUndefined();
	});

	test('stored and deflated entries both read', async () => {
		const text = JSON.stringify({ id: '2', name: 'x'.repeat(5000) });
		const archive = await zipOf([
			{ name: 'Account/user.json', text: '{"id":"1"}' },
			{ name: 'Account/avatar.png', text: 'not read' },
			{ name: 'package/Servers/9/guild.json', text, deflate: true },
			{ name: 'Messages/c5/messages.json', text: '[]' },
		]);

		expect(await readDataPackage(archive)).toEqual({
			'account/user.json': '{"id":"1"}',
			'servers/9/guild.json': text,
			'messages/c5/messages.json': '[]',
		});
	});

	test('a file that is not a zip is refused', async () => {
		await expect(readDataPackage(new Blob(['hello']))).rejects.toThrow('not a zip');
	});
});
