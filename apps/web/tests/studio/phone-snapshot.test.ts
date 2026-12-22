import { describe, expect, test } from 'bun:test';

import { Directory, File, OpenFile, PreopenDirectory } from '@bjorn3/browser_wasi_shim';

import { packSnapshot, unpackSnapshot } from '~/studio/engine/phone-snapshot';

function phoneFiles() {
	const storage = new File(new Uint8Array([1, 2, 3, 4]));
	const settings = new File(new TextEncoder().encode('[astral]\n'));
	const plugins = new Directory([['main.lua', new File(new TextEncoder().encode('return 1'))]]);
	const root = new Directory([
		[
			'astral',
			new Directory([
				['settings.toml', settings],
				['plugins', plugins],
			]),
		],
		['plugin-storage.sqlite', storage],
	]);

	return { root, storage };
}

function textAt(root: Directory, path: string) {
	let entry: unknown = root;

	for (const part of path.split('/')) {
		entry = entry instanceof Directory ? entry.contents.get(part) : undefined;
	}

	return entry instanceof File ? new TextDecoder().decode(entry.data) : undefined;
}

describe('phone snapshots', () => {
	test('restore memory, files, inode numbers and open descriptors', () => {
		const { root, storage } = phoneFiles();
		const opened = new OpenFile(storage);

		opened.file_pos = 3n;

		const preopen = new PreopenDirectory('/', root.contents);
		const memory = new Uint8Array([9, 8, 7, 6, 5]);
		const packed = packSnapshot(
			memory,
			root,
			[undefined, undefined, undefined, preopen, opened],
			['flow'],
			{ plugins: 1 },
		);
		const snapshot = unpackSnapshot(packed);

		expect([...snapshot.memory]).toEqual([...memory]);
		expect(snapshot.screens).toEqual(['flow']);
		expect(snapshot.booted).toEqual({ plugins: 1 });
		expect(textAt(snapshot.files, 'astral/settings.toml')).toBe('[astral]\n');
		expect(textAt(snapshot.files, 'astral/plugins/main.lua')).toBe('return 1');

		const restoredPreopen = new PreopenDirectory('/', snapshot.files.contents);
		const fds = snapshot.fds(restoredPreopen);
		const reopened = fds[4];

		expect(fds.slice(0, 4)).toEqual([undefined, undefined, undefined, undefined]);
		expect(reopened).toBeInstanceOf(OpenFile);
		expect((reopened as OpenFile).file_pos).toBe(3n);
		expect((reopened as OpenFile).file).toBe(
			snapshot.files.contents.get('plugin-storage.sqlite') as File,
		);
		expect((reopened as OpenFile).file.ino).toBe(storage.ino);
	});

	test('a resumed file written through its descriptor changes the restored tree', () => {
		const { root, storage } = phoneFiles();
		const snapshot = unpackSnapshot(
			packSnapshot(
				new Uint8Array(),
				root,
				[undefined, undefined, undefined, undefined, new OpenFile(storage)],
				[],
				null,
			),
		);
		const reopened = snapshot.fds(
			new PreopenDirectory('/', snapshot.files.contents),
		)[4] as OpenFile;

		reopened.fd_write(new Uint8Array([42]));

		const restored = snapshot.files.contents.get('plugin-storage.sqlite') as File;

		expect(restored.data[0]).toBe(42);
	});
});
