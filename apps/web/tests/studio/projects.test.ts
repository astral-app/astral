import { expect, test } from 'bun:test';

import { Projects, type NewAddon } from '~/studio/workspace/projects';

function addon(kind: NewAddon['kind'], name: string): NewAddon {
	return { kind, name, source: `${name} source` };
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
	expect(projects.cloudState()).toEqual({
		...saved,
		collections: [{ ...saved.collections[0], name: 'My addons' }],
	});
});

test('the open addon is followed when another browser moved it', () => {
	const { projects, home, plugin } = filled();
	const other = projects.createProject('Other').id;

	projects.select({ project: home, addon: plugin });

	const state = projects.cloudState();
	const [from, to] = state.collections;

	to.plugins.push(...from.plugins.splice(0, 1));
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
