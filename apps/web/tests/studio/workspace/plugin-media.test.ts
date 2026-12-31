import { beforeEach, expect, test } from 'bun:test';

import type { AddonFile } from '~/studio/workspace/addon-files';
import { readPackFiles } from '~/studio/workspace/pack-store';
import { mediaProblem, pluginMedia } from '~/studio/workspace/plugin-media';

import { openStudio } from '../open-studio';
import { browserStorage } from './browser-storage';

const { addonsIn, buildAddon } = await import('~/studio/workspace/addon-files');

const KILOBYTE = 1024;
const SPROUT = picture('assets/sprout.png', 1, 2, 3);
const DING = picture('ding.mp3', 4, 5);

beforeEach(() => browserStorage());

function picture(name: string, ...bytes: number[]): AddonFile {
	return { name, bytes: new Uint8Array(bytes) };
}

async function openPlugin() {
	const studio = openStudio();
	const { projects } = studio.workspace;
	const project = projects.home().id;
	const addon = projects.addAddon(project, { kind: 'plugin', name: 'Sprout', source: 'x()' });
	const open = { project, addon: addon?.id ?? '' };

	projects.select(open);
	await studio.workspace.start();

	return { ...studio, projects, open };
}

test('a picture stays with its plugin, and undo brings back a deleted one', async () => {
	const { session, workspace, projects, open } = await openPlugin();

	await workspace.addMedia([SPROUT, DING]);
	expect(session.openPath).toBe('ding.mp3');
	expect(workspace.dirty).toBe(true);
	workspace.saveNow();
	expect(await readPackFiles(open.addon)).toEqual([SPROUT, DING]);
	expect(projects.find(open)?.files).toBe(2);

	session.moveFile(SPROUT.name);
	workspace.saveNow();
	expect(await readPackFiles(open.addon)).toEqual([DING]);
	expect(projects.find(open)?.files).toBe(1);

	session.undo();
	expect(session.media).toEqual([SPROUT, DING]);
	session.undo();
	expect(session.media).toEqual([]);
	expect(session.openPath).toBe('main.lua');
	session.redo();
	expect(session.media).toEqual([SPROUT, DING]);
});

test('renaming a picture keeps its bytes', async () => {
	const { session, workspace } = await openPlugin();

	await workspace.addMedia([SPROUT]);
	session.moveFile(SPROUT.name, 'assets/leaf.png');
	expect(session.media).toEqual([{ ...SPROUT, name: 'assets/leaf.png' }]);
});

test('an exported plugin comes back with the same files', () => {
	const built = buildAddon(
		{ kind: 'plugin', name: 'Sprout', source: 'x()', files: [SPROUT, DING], modules: {} },
		{ permissions: () => [] },
	);
	const encoder = new TextEncoder();
	const unpacked = built.files.map(({ name, text, bytes }) => ({
		name: `${built.id}/${name}`,
		bytes: new Uint8Array(bytes ?? encoder.encode(text)),
	}));
	const [addon] = addonsIn(unpacked, 'Imported');

	expect(addon.source).toBe('x()');
	expect(addon.files).toEqual([SPROUT, DING]);
});

test('only what a phone takes can be added', () => {
	expect(mediaProblem([SPROUT, DING])).toBeUndefined();
	expect(mediaProblem([picture('a.gif', 1)])).toContain('not a PNG');
	expect(mediaProblem([picture('../a.png', 1)])).toContain('Use letters');
	expect(mediaProblem([{ name: 'a.png', bytes: new Uint8Array(385 * KILOBYTE) }])).toContain(
		'384 kB',
	);

	const many = Array.from({ length: 6 }, (_, index) => ({
		name: `a${index}.png`,
		bytes: new Uint8Array(384 * KILOBYTE),
	}));

	expect(mediaProblem(many)).toContain('2 MB');
	expect(pluginMedia([...many, picture('b.txt', 1)])).toHaveLength(5);
});
