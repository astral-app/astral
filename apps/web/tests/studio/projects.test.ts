import { expect, test } from 'bun:test';

import { Projects, type NewAddon, type SavedAddon } from '~/studio/workspace/projects';

function addon(kind: NewAddon['kind'], name: string): NewAddon {
	return { kind, name, source: `${name} source` };
}

function movedNow(saved: SavedAddon): SavedAddon {
	return { ...saved, updated: Date.now() + 1 };
}

function filled() {
	const projects = new Projects();
	const home = projects.home().id;
	const plugin = projects.addAddon(home, addon('plugin', 'Toast'))?.id ?? '';
	const theme = projects.addAddon(home, addon('theme', 'Night'))?.id ?? '';

	return { projects, home, plugin, theme };
}

test('a project holds any number of every kind', () => {
	const { projects, home } = filled();

	projects.addAddon(home, addon('theme', 'Night'));
	projects.addAddon(home, addon('icon-pack', 'Icons'));
	projects.addAddon(home, addon('font-pack', 'Font'));
	projects.addAddon(home, addon('emoji-pack', 'Emoji'));

	expect(projects.project(home)?.addons.map(({ kind, name }) => [kind, name])).toEqual([
		['plugin', 'Toast'],
		['theme', 'Night'],
		['theme', 'Night 2'],
		['icon-pack', 'Icons'],
		['font-pack', 'Font'],
		['emoji-pack', 'Emoji'],
	]);
});

test('an addon moves into another project and stays open', () => {
	const { projects, home, plugin } = filled();
	const other = projects.createProject('Other');

	projects.select({ project: home, addon: plugin });
	projects.moveAddon({ project: home, addon: plugin }, other.id);

	expect(projects.project(home)?.addons.map((entry) => entry.name)).toEqual(['Night']);
	expect(projects.project(other.id)?.addons.map((entry) => entry.name)).toEqual(['Toast']);
	expect(projects.open).toEqual({ project: other.id, addon: plugin });
	expect(projects.current?.source).toBe('Toast source');
});

test('an addon dropped on another goes in front of it', () => {
	const { projects, home, plugin, theme } = filled();

	projects.moveAddon({ project: home, addon: theme }, home, plugin);

	expect(projects.project(home)?.addons.map((entry) => entry.name)).toEqual(['Night', 'Toast']);
});

test('projects move in front of another one and to the end', () => {
	const { projects, home, plugin } = filled();
	const second = projects.createProject('Second').id;
	const third = projects.createProject('Third').id;
	const order = () => projects.projects.map(({ id }) => id);

	projects.moveProject(third, home);
	expect(order()).toEqual([third, home, second]);

	projects.moveProject(third);
	expect(order()).toEqual([home, second, third]);
	expect(projects.addon(plugin)?.source).toBe('Toast source');
});

test('work saved before projects held every kind opens as plugins and keeps everything but the old default name', () => {
	const projects = new Projects();
	const saved = {
		collections: [
			{
				id: 'c',
				name: 'My plugins',
				expanded: true,
				updated: 1,
				plugins: [{ id: 'p', name: 'Old', source: 'print()', updated: 1 }],
			},
		],
		deleted: {},
	};

	projects.adopt(saved);

	expect(projects.find({ project: 'c', addon: 'p' })?.source).toBe('print()');
	expect(projects.cloudState().collections).toContainEqual({
		...saved.collections[0],
		name: 'My addons',
	});
});

test('the open addon is followed when another browser moved it', () => {
	const { projects, home, plugin } = filled();
	const other = projects.createProject('Other').id;

	projects.select({ project: home, addon: plugin });

	const state = projects.cloudState();
	const [from, to] = state.collections;

	to.plugins.push(...from.plugins.splice(0, 1).map(movedNow));
	projects.adopt(state);

	expect(projects.open).toEqual({ project: other, addon: plugin });
});

test('deleting leaves tombstones for the project and its addons', () => {
	const { projects, home, plugin, theme } = filled();

	projects.wear('theme', theme);
	projects.removeProject(home);

	expect(Object.keys(projects.deleted).sort()).toEqual([home, plugin, theme].sort());
	expect(projects.wornAddon('theme')).toBeUndefined();
});

function withBundle() {
	const { projects, home, plugin, theme } = filled();
	const parts = {
		theme: { id: theme, name: 'Night' },
		'sound-pack': { id: 'gone', name: 'Bells' },
	};
	const bundle = projects.addAddon(home, { ...addon('bundle', 'Evening'), parts });

	if (!bundle) {
		throw new Error('The project took no bundle');
	}

	return { projects, home, plugin, theme, bundle, parts };
}

test('a bundle is saved as a theme with parts, which a studio from before bundles leaves alone', () => {
	const { projects, home, bundle, parts } = withBundle();
	const state = projects.cloudState();
	const saved = state.collections[0].plugins.find((entry) => entry.id === bundle.id);

	expect(saved).toMatchObject({ kind: 'theme', source: 'Evening source', parts });

	const reopened = new Projects();

	reopened.adopt(structuredClone(state));

	expect(reopened.find({ project: home, addon: bundle.id })).toMatchObject({
		kind: 'bundle',
		parts,
	});
	expect(reopened.cloudState().collections).toContainEqual(state.collections[0]);
});

test('an empty bundle stays a bundle', () => {
	const { projects, home } = filled();
	const bundle = projects.addAddon(home, { ...addon('bundle', 'Empty'), parts: {} });
	const reopened = new Projects();

	reopened.adopt(projects.cloudState());

	expect(reopened.addon(bundle?.id)?.kind).toBe('bundle');
});

test('a bundle knows its parts and loses the deleted ones', () => {
	const { projects, home, theme, bundle } = withBundle();

	expect(projects.partsOf(bundle).map(([kind, part]) => [kind, part.id])).toEqual([
		['theme', theme],
	]);
	expect(projects.bundlesWith(theme).map(({ name }) => name)).toEqual(['Evening']);

	projects.removeAddon({ project: home, addon: theme });

	expect(projects.partsOf(bundle)).toEqual([]);
});

test('a bundle is on the phone while all its parts are', () => {
	const { projects, theme, bundle } = withBundle();

	expect(projects.isWorn(bundle)).toBe(false);

	projects.wear('theme', theme);

	expect(projects.isWorn(bundle)).toBe(true);
});

test('saving a bundle writes its parts and saving another addon adds none', () => {
	const { projects, home, plugin, theme, bundle } = withBundle();

	projects.save({ project: home, addon: bundle.id }, { name: 'Late', source: 'late', parts: {} });
	projects.save({ project: home, addon: plugin }, { name: 'Toast', source: 'print()' });

	expect(projects.addon(bundle.id)?.parts).toEqual({});
	expect(projects.bundlesWith(theme)).toEqual([]);
	expect(projects.addon(plugin)?.parts).toBeUndefined();
});
