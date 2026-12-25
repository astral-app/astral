import { afterEach, beforeEach, expect, test } from 'bun:test';

import { Projects, type SavedAddon } from '~/studio/workspace/projects';
import { changedText, type StoredChange } from '~/studio/workspace/stored-change';
import { tellTabs } from '~/studio/workspace/tabs';

import { openStudio } from '../open-studio';
import { browserStorage } from './browser-storage';

const PROJECTS = 'astral.playground.collections';
const HISTORY = 'astral.playground.history';

let stored: Map<string, string>;

beforeEach(() => (stored = browserStorage()));
afterEach(() => Bun.sleep(5));

function save(key: string, change: StoredChange) {
	stored.set(key, changedText(stored.get(key), change) ?? '');
	tellTabs({ from: 'another tab', key, change });
}

async function otherTab() {
	const projects = new Projects();

	await projects.load();

	return {
		projects,
		save: () =>
			save(PROJECTS, { kind: 'projects', text: JSON.stringify(projects.cloudState()) }),
	};
}

async function studioOn(source: string) {
	const studio = openStudio();
	const { projects } = studio.workspace;
	const project = projects.home().id;
	const addon = projects.addAddon(project, { kind: 'plugin', name: 'One', source });
	const open = { project, addon: addon?.id ?? '' };

	projects.select(open);
	await studio.workspace.start();

	return { ...studio, projects, open };
}

function edited(projects: Projects, id: string, change: Partial<SavedAddon>) {
	const state = projects.cloudState();
	const addon = state.collections
		.flatMap(({ plugins }) => plugins)
		.find((entry) => entry.id === id);

	Object.assign(addon ?? {}, change);

	return { kind: 'projects', text: JSON.stringify(state) } as const;
}

test('what one tab adds survives what the other saves later', async () => {
	const { workspace, session, projects, open } = await studioOn('v1');
	const other = await otherTab();

	other.projects.addAddon(open.project, { kind: 'plugin', name: 'Two', source: 'new' });
	session.editedText('v2');
	workspace.saveNow();

	const again = await otherTab();

	expect(again.projects.find(open)?.source).toBe('v2');
	expect(again.projects.project(open.project)?.addons.map(({ name }) => name)).toEqual([
		'One',
		'Two',
	]);

	other.save();
	await Bun.sleep(5);
	expect(projects.project(open.project)?.addons.map(({ name }) => name)).toEqual(['One', 'Two']);
	expect(projects.find(open)?.source).toBe('v2');
});

test('an addon open in both tabs follows the newer one, and typed text is never dropped', async () => {
	const { session, workspace, projects, open } = await studioOn('v1');

	save(PROJECTS, edited(projects, open.addon, { source: 'tab b', updated: Date.now() + 1 }));
	await Bun.sleep(5);
	expect(session.source).toBe('tab b');

	session.editedText('typed in a');
	save(PROJECTS, edited(projects, open.addon, { source: 'tab b 2', updated: Date.now() - 1 }));
	await Bun.sleep(5);
	expect(session.source).toBe('typed in a');
	expect(projects.find(open)?.source).toBe('typed in a');
	expect(workspace.history.versions(open.addon).map(({ source }) => source)).toContain('tab b 2');
});

test('versions saved in one tab stay when the other saves one', async () => {
	const { workspace, open } = await studioOn('v1');

	stored.set(HISTORY, JSON.stringify({ elsewhere: [{ at: 1, source: 'kept' }] }));
	workspace.history.record(open.addon, { source: 'mine' }, true);

	expect(JSON.parse(stored.get(HISTORY) ?? '{}')).toMatchObject({
		elsewhere: [{ source: 'kept' }],
		[open.addon]: [{ source: 'mine' }],
	});

	save(HISTORY, { kind: 'version', addon: open.addon, version: { at: 5, source: 'theirs' } });
	await Bun.sleep(5);
	expect(workspace.history.versions(open.addon).map(({ source }) => source)).toEqual([
		'mine',
		'theirs',
	]);
});
