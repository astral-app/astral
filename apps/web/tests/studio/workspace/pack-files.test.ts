import { beforeEach, expect, test } from 'bun:test';

import { openStudio } from '../open-studio';

import type { CloudState, SavedAddon } from '~/studio/workspace/projects';

import { browserStorage } from './browser-storage';

const { edit } = await import('~/studio/builders/editable');
const { packedFile } = await import('~/studio/builders/icon-pack');
const { writePackFiles } = await import('~/studio/workspace/pack-store');

const BELL = { name: 'icons/bell@3x.png', bytes: new Uint8Array([1, 2, 3]) };

beforeEach(() => {
	browserStorage();
});

async function studioWith(pack: SavedAddon) {
	const studio = openStudio();
	const { projects } = studio.workspace;
	const [home] = projects.cloudState().collections;

	projects.adopt({ collections: [{ ...home, plugins: [pack] }], deleted: {} });
	projects.select({ project: home.id, addon: pack.id });
	await studio.workspace.start();

	return { ...studio, saved: () => projects.addon(pack.id) };
}

function pack(id: string, files?: number): SavedAddon {
	const source = JSON.stringify({ name: 'Icons', description: 'Mine' });

	return { id, kind: 'icon-pack', name: 'Icons', source, files, updated: 1 };
}

test('describing a pack where its pictures are missing does not mark them gone', async () => {
	const { studio, workspace, saved } = await studioWith(pack('elsewhere', 5));

	edit(studio.iconPack, (draft) => (draft.description = 'Better'));
	workspace.saveNow();
	expect(saved()?.source).toContain('Better');
	expect(saved()?.files).toBe(5);

	edit(studio.iconPack, (draft) => {
		draft.icons.lock = packedFile('lock.png', new Uint8Array([9]));
	});
	workspace.saveNow();
	expect(saved()?.files).toBe(6);

	edit(studio.iconPack, (draft) => {
		delete draft.icons.lock;
	});
	workspace.saveNow();
	expect(saved()?.files).toBe(5);
});

test('pictures kept here show even when another browser marked them gone', async () => {
	writePackFiles('here', [BELL]);

	const { studio, workspace, saved } = await studioWith(pack('here'));

	expect(Object.keys(studio.iconPack.icons)).toEqual(['bell']);
	edit(studio.iconPack, (draft) => (draft.description = 'Better'));
	workspace.saveNow();
	expect(saved()?.files).toBe(1);

	edit(studio.iconPack, (draft) => {
		delete draft.icons.bell;
	});
	workspace.saveNow();
	expect(saved()?.files).toBeUndefined();
});

test('a synced change to a pack keeps the pictures that are here', async () => {
	writePackFiles('synced', [BELL]);

	const { studio, workspace } = await studioWith(pack('synced', 1));
	const state: CloudState = workspace.projects.cloudState();
	const source = JSON.stringify({ name: 'Icons', description: 'From the laptop' });

	Object.assign(state.collections[0].plugins[0], { source, updated: Date.now() + 1 });
	await workspace.takeAccount(state);

	expect(studio.iconPack.description).toBe('From the laptop');
	expect(Object.keys(studio.iconPack.icons)).toEqual(['bell']);
});
