import { beforeEach, expect, test } from 'bun:test';

import { DRAFT_DRAG, addonDrag, entryBehind, placeAddon } from '~/studio/projects/tree-drag';

import { openStudio } from '../open-studio';
import { browserStorage } from './browser-storage';

beforeEach(browserStorage);

function names(workspace: ReturnType<typeof openStudio>['workspace'], project: string) {
	return workspace.projects.project(project)?.addons.map(({ name }) => name);
}

test('a drop beside an entry lands on that side of it', () => {
	const ids = ['a', 'b', 'c'];

	expect(entryBehind(ids, 'b', 'before')).toBe('b');
	expect(entryBehind(ids, 'b', 'after')).toBe('c');
	expect(entryBehind(ids, 'c', 'after')).toBeUndefined();
});

test('an example dragged into a project is saved there, where it was dropped', async () => {
	const { workspace } = openStudio();

	await workspace.start();

	const { projects } = workspace;
	const project = projects.createProject('Second').id;
	const title = workspace.title;

	expect(projects.open).toBeNull();

	const one = projects.addAddon(project, { kind: 'plugin', name: 'One', source: '1' });

	placeAddon(workspace, DRAFT_DRAG.value, project, one?.id);

	expect(names(workspace, project)).toEqual([title, 'One']);
	expect(projects.current?.name).toBe(title);
	expect(workspace.draft).toBeNull();
});

test('a saved addon moves to the end of another project', () => {
	const { workspace } = openStudio();
	const { projects } = workspace;
	const home = projects.home().id;
	const project = projects.createProject('Second').id;
	const one = projects.addAddon(home, { kind: 'plugin', name: 'One', source: '1' })?.id ?? '';

	projects.addAddon(project, { kind: 'plugin', name: 'Two', source: '2' });
	placeAddon(workspace, addonDrag(home, one).value, project);

	expect(names(workspace, home)).toEqual([]);
	expect(names(workspace, project)).toEqual(['Two', 'One']);
});
