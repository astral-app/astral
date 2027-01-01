import { afterEach, beforeEach, expect, test } from 'bun:test';

import { openStudio } from '../open-studio';
import { browserStorage } from './browser-storage';

type Entry = string | Folder;

const encoder = new TextEncoder();

/** A folder on a computer, as the browser hands it to a page. */
class Folder {
	readonly kind = 'directory';
	readonly entries = new Map<string, Entry>();

	constructor(readonly name: string) {}

	write(path: string, text: string) {
		const [first, ...rest] = path.split('/');

		if (rest.length === 0) {
			this.entries.set(first, text);

			return;
		}

		const folder = this.entries.get(first) ?? new Folder(first);

		this.entries.set(first, folder);
		(folder as Folder).write(rest.join('/'), text);
	}

	async *values() {
		for (const [name, entry] of this.entries) {
			yield entry instanceof Folder
				? entry
				: {
						kind: 'file',
						name,
						getFile: async () => new File([encoder.encode(entry)], name),
					};
		}
	}

	get handle() {
		return this as unknown as FileSystemDirectoryHandle;
	}
}

let stop: () => void = () => undefined;

beforeEach(() => {
	browserStorage();
});

afterEach(() => stop());

async function following() {
	const studio = openStudio();
	const folder = new Folder('counter');

	folder.write('manifest.toml', JSON.stringify({ name: 'Counter' }));
	folder.write('main.lua', 'print(1)');
	folder.write('lib/count.lua', 'return 1');
	folder.write('.git/HEAD', 'ref: refs/heads/main');
	await studio.workspace.start();
	await studio.workspace.folder.open(folder.handle);
	stop = () => studio.workspace.folder.stop();

	return { ...studio, folder, link: studio.workspace.folder };
}

test('a folder opens as an addon and its saved files reach the editor', async () => {
	const { session, workspace, folder, link } = await following();

	expect([workspace.title, session.source, session.files]).toEqual([
		'Counter',
		'print(1)',
		{ 'lib/count.lua': 'return 1' },
	]);

	folder.write('main.lua', 'print(2)');
	await link.look();
	expect(session.source).toBe('print(2)');
	expect(workspace.projects.current?.source).toBe('print(2)');
});

test('a renamed file moves and a deleted one goes', async () => {
	const { session, folder, link } = await following();
	const library = folder.entries.get('lib') as Folder;

	library.entries.delete('count.lua');
	library.write('total.lua', 'return 1');
	await link.look();
	expect(session.files).toEqual({ 'lib/total.lua': 'return 1' });

	folder.entries.delete('lib');
	await link.look();
	expect(Object.keys(session.files)).toEqual([]);
});

test('an edit in the studio is not lost without asking', async () => {
	const { session, workspace, folder, link } = await following();

	session.editedText('print("typed here")');
	folder.write('main.lua', 'print("saved there")');

	const kept = link.look();

	await Bun.sleep(5);
	expect(workspace.dialogs.active?.kind).toBe('confirm');
	workspace.dialogs.active?.resolve(false as never);
	await kept;
	expect(session.source).toBe('print("typed here")');

	session.editedText('print("typed again")');
	folder.write('main.lua', 'print("saved again")');

	const replaced = link.look();

	await Bun.sleep(5);
	workspace.dialogs.active?.resolve(true as never);
	await replaced;
	expect(session.source).toBe('print("saved again")');
	expect(
		workspace.history
			.versions(workspace.projects.open?.addon ?? '')
			.some(({ source }) => source === 'print("typed again")'),
	).toBe(true);
});

test('a folder without its main file is told once and followed again after', async () => {
	const { session, workspace, folder, link } = await following();

	folder.entries.delete('main.lua');
	folder.entries.delete('manifest.toml');
	folder.entries.delete('lib');
	await link.look();
	expect(workspace.dialogs.active?.title).toBe("Couldn't read counter");
	workspace.dialogs.dismiss();
	await link.look();
	expect(workspace.dialogs.active).toBeNull();
	expect(session.source).toBe('print(1)');

	folder.write('main.lua', 'print(3)');
	folder.write('manifest.toml', JSON.stringify({ name: 'Counter' }));
	await link.look();
	expect(session.source).toBe('print(3)');
});

test('another open addon stays as it is', async () => {
	const { session, workspace, folder, link } = await following();
	const project = workspace.projects.home().id;
	const other = workspace.projects.addAddon(project, {
		kind: 'plugin',
		name: 'Other',
		source: 'other',
	});
	const counter = workspace.projects.open;

	await workspace.openAddon({ project, addon: other?.id ?? '' });
	folder.write('main.lua', 'print(4)');
	await link.look();
	expect(session.source).toBe('other');

	await workspace.openAddon(counter!);
	await link.look();
	expect(session.source).toBe('print(4)');
});
