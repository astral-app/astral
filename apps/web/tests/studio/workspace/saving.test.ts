import { beforeEach, expect, test } from 'bun:test';

import type { CloudState, SavedAddon } from '~/studio/workspace/projects';

import { openStudio } from '../open-studio';
import { Account, browserStorage } from './browser-storage';

const SESSION = 'signed-in';

beforeEach(() => {
	browserStorage();
	localStorage.setItem('astral.playground.session', SESSION);
});

async function studioOn(source: string) {
	const studio = openStudio();
	const { projects } = studio.workspace;
	const project = projects.home().id;
	const addon = projects.addAddon(project, { kind: 'plugin', name: 'One', source });
	const open = { project, addon: addon?.id ?? '' };

	projects.select(open);
	await studio.workspace.start();

	return { ...studio, projects: studio.workspace.projects, open };
}

function editedElsewhere(state: object, change: Partial<SavedAddon>): CloudState {
	const copy = structuredClone(state) as CloudState;

	Object.assign(copy.collections[0].plugins[0], change);

	return copy;
}

test('what is typed, added, renamed and deleted during a sync stays', async () => {
	const account = new Account((sent) => sent);
	const { session, workspace, projects, open } = await studioOn('v1');
	const spare = projects.addAddon(open.project, { kind: 'plugin', name: 'Spare', source: 's' });

	await account.answer();

	const syncing = workspace.cloud.sync();

	session.editedText('v2 typed while syncing');
	projects.addAddon(open.project, { kind: 'plugin', name: 'Two', source: 'new' });
	projects.removeAddon({ ...open, addon: spare?.id ?? '' });
	projects.renameProject(open.project, 'Renamed');
	await account.answer();
	await syncing;

	expect(session.source).toBe('v2 typed while syncing');
	expect(projects.project(open.project)?.name).toBe('Renamed');
	expect(
		projects.project(open.project)?.addons.map(({ name, source }) => [name, source]),
	).toEqual([
		['One', 'v2 typed while syncing'],
		['Two', 'new'],
	]);
});

test('a newer version from another computer reaches the editor and can be undone', async () => {
	let elsewhere: Partial<SavedAddon> = {};
	const account = new Account((sent) => editedElsewhere(sent, elsewhere));
	const { session, workspace, projects, open } = await studioOn('v1');

	await account.answer();
	elsewhere = { source: 'v2 from the laptop', updated: Date.now() + 1000 };

	const syncing = workspace.cloud.sync();

	await account.answer();
	await syncing;
	expect(session.source).toBe('v2 from the laptop');
	expect(workspace.dirty).toBe(false);

	session.undo();
	workspace.saveNow();
	expect(projects.find(open)?.source).toBe('v1');
});

test('when two computers changed an addon, the older version is kept in its history', async () => {
	let elsewhere: Partial<SavedAddon> = {};
	const account = new Account((sent) => editedElsewhere(sent, elsewhere));
	const { session, workspace, open } = await studioOn('v1');

	await account.answer();
	elsewhere = { source: 'laptop', updated: Date.now() + 1 };

	const first = workspace.cloud.sync();

	await Bun.sleep(5);
	session.editedText('typed here');
	await account.answer();
	await first;
	expect(session.source).toBe('typed here');
	expect(workspace.history.versions(open.addon).map(({ source }) => source)).toContain('laptop');

	elsewhere = { source: 'laptop again', updated: Date.now() + 60_000 };

	const second = workspace.cloud.sync();

	await account.answer();
	await second;
	expect(session.source).toBe('laptop again');
	expect(workspace.history.versions(open.addon).map(({ source }) => source)).toContain(
		'typed here',
	);
});

test('an addon deleted on another computer stays in the editor as a draft', async () => {
	const deleted: CloudState = { collections: [], deleted: {} };
	const account = new Account((sent) => {
		const [project] = (sent as CloudState).collections;

		return Object.keys(deleted.deleted).length > 0
			? { collections: [{ ...project, plugins: [] }], deleted: deleted.deleted }
			: sent;
	});
	const { session, workspace, projects, open } = await studioOn('v1');

	await account.answer();
	deleted.deleted = { [open.addon]: Date.now() + 1000 };

	const syncing = workspace.cloud.sync();

	await account.answer();
	await syncing;
	expect(projects.open).toBeNull();
	expect(workspace.draft).toBe('One');
	expect(session.source).toBe('v1');
});

test('what a manifest says is saved with its plugin and stays through later edits', async () => {
	const { session, workspace, projects, open } = await studioOn('v1');

	session.details = { version: '1.4.2', network_hosts: ['news.example.com'] };
	workspace.saveNow();
	session.editedText('v2');
	workspace.saveNow();

	expect(projects.find(open)).toMatchObject({
		source: 'v2',
		details: { version: '1.4.2', network_hosts: ['news.example.com'] },
	});
	expect(workspace.built().files[0].text).toContain('news.example.com');

	await workspace.duplicateAddon(open);
	expect(projects.projects[0].addons.at(-1)?.details).toMatchObject({ version: '1.4.2' });
});
