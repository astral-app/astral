import { expect, test } from 'bun:test';

import { packedFiles, unpackedFiles } from '~/studio/workspace/packed-files';

const MEGABYTE = 1 << 20;

function picture(index: number, bytes = [index % 256, 7]) {
	return { name: `emoji/${index}.png`, bytes: new Uint8Array(bytes) };
}

function names(files: { name: string }[]) {
	return files.map(({ name }) => name).sort();
}

test('a set of thousands of pictures becomes a few files and comes back whole', async () => {
	const files = Array.from({ length: 3000 }, (_, index) => picture(index));
	const packed = await packedFiles(files);
	const back = packed.flatMap(({ bytes }) => unpackedFiles(bytes));

	expect(packed.length).toBeLessThanOrEqual(32);
	expect(names(back)).toEqual(names(files));
	expect(back.find(({ name }) => name === 'emoji/300.png')?.bytes).toEqual(
		new Uint8Array([300 % 256, 7]),
	);
});

test('the order of the files does not matter, and one changed picture changes one file', async () => {
	const files = Array.from({ length: 200 }, (_, index) => picture(index));
	const hashes = async (some: typeof files) => (await packedFiles(some)).map(({ hash }) => hash);
	const before = await hashes(files);

	expect(await hashes([...files].reverse())).toEqual(before);

	const after = await hashes([...files.slice(1), picture(0, [9])]);

	expect(after.filter((hash) => !before.includes(hash))).toHaveLength(1);
});

test('big files stay on their own', async () => {
	const big = { name: 'fonts/big.ttf', bytes: new Uint8Array(2 * MEGABYTE) };
	const packed = await packedFiles([big, picture(1)]);

	expect(packed).toHaveLength(2);
	expect(packed.every(({ bytes }) => bytes.length < 3 * MEGABYTE)).toBe(true);
});

test('something else than a stored file is refused', () => {
	const text = new TextEncoder().encode('{}');
	const whole = new Uint8Array([2, 0, 0, 0, ...text]);

	expect(() => unpackedFiles(whole)).toThrow();
});
