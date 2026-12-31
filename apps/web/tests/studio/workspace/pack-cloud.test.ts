import { beforeEach, expect, test } from 'bun:test';

import type { CloudState, SavedAddon } from '~/studio/workspace/projects';

import { openStudio } from '../open-studio';
import { browserStorage } from './browser-storage';

const { edit } = await import('~/studio/builders/editable');
const { packedFile } = await import('~/studio/builders/icon-pack');
const { hearPackFiles, writePackFiles } = await import('~/studio/workspace/pack-store');
const { hostedAddon, readHosted } = await import('~/studio/workspace/hosted-share');

const BELL = { name: 'icons/bell@3x.png', bytes: new Uint8Array([1, 2, 3]) };
const PACK: SavedAddon = {
	id: 'pack',
	kind: 'icon-pack',
	name: 'Icons',
	source: JSON.stringify({ name: 'Icons', description: 'Mine' }),
	files: 1,
	updated: 1,
};

class Service {
	readonly files = new Map<string, Uint8Array>();
	readonly shares = new Map<string, object>();
	state: CloudState | undefined;
	mode: 'ready' | 'old' | 'full' | 'broken' = 'ready';

	answer = async (address: string, { method = 'GET', body }: RequestInit = {}) => {
		const path = new URL(address).pathname;
		const [, , , part, name, , file] = path.split('/');

		if (path.endsWith('/workspace')) {
			const sent = JSON.parse(String(body)) as CloudState;
			const [mine] = sent.collections.flatMap(({ plugins }) => plugins);
			const [kept] = this.state?.collections.flatMap(({ plugins }) => plugins) ?? [];

			if (!kept || (mine && mine.updated >= kept.updated)) {
				this.state = sent;
			}

			return Response.json(this.state);
		}

		if (part !== 'files' && part !== 'shares') {
			return Response.json({ user: { id: '1', name: 'Ada', image: null } });
		}

		if (this.mode === 'old') {
			throw new TypeError('Failed to fetch');
		}

		if (part === 'shares') {
			return this.shared(name, file, String(body));
		}

		return this.stored(method, name, body);
	};

	private stored(method: string, name: string | undefined, body: RequestInit['body']) {
		if (!name) {
			const { files } = JSON.parse(String(body)) as { files: string[] };

			return Response.json({
				missing: files.filter((hash) => !this.files.has(hash)),
				used: 0,
				limit: 1,
			});
		}

		if (method === 'PUT') {
			if (this.mode === 'full') {
				return Response.json({ message: 'No room.' }, { status: 413 });
			}

			this.files.set(name, body as Uint8Array);

			return Response.json({ files: [name] });
		}

		return this.sent(name);
	}

	private sent(name: string) {
		const bytes = this.files.get(name);

		if (this.mode === 'broken') {
			return new Response(null, { status: 500 });
		}

		return bytes
			? new Response(new Uint8Array(bytes))
			: Response.json({ code: 'not_found' }, { status: 404 });
	}

	private shared(id: string | undefined, file: string | undefined, body: string) {
		if (!id) {
			this.shares.set('one', JSON.parse(body) as object);

			return Response.json({ id: 'one', expires_at: Date.UTC(2027, 0, 1) });
		}

		if (file) {
			return this.sent(file);
		}

		const share = this.shares.get(id);

		return share ? Response.json(share) : new Response(null, { status: 404 });
	}
}

let service: Service;

function newBrowser() {
	browserStorage();
	localStorage.setItem('astral.playground.session', 'signed-in');
	hearPackFiles({ key: `astral.playground.files.${PACK.id}`, from: 'test' });
}

beforeEach(() => {
	service = new Service();
	newBrowser();
	Object.assign(globalThis, { fetch: service.answer });
});

async function opened(pack?: SavedAddon) {
	const studio = openStudio();
	const { projects, cloud } = studio.workspace;

	if (pack) {
		const [home] = projects.cloudState().collections;

		projects.adopt({ collections: [{ ...home, plugins: [pack] }], deleted: {} });
		projects.select({ project: home.id, addon: pack.id });
	}

	await studio.workspace.start();

	while (cloud.status.kind !== 'synced' && cloud.status.kind !== 'failed') {
		await Bun.sleep(1);
	}

	const open = async () => {
		const place = projects.placeOf(PACK.id);

		if (place) {
			await studio.workspace.openAddon(place);
		}
	};

	return { ...studio, projects, cloud, open, saved: () => projects.addon(PACK.id) };
}

function icons(studio: Awaited<ReturnType<typeof opened>>) {
	return Object.keys(studio.studio.iconPack.icons).sort();
}

test("a pack's pictures reach another browser, and what is added there comes back", async () => {
	writePackFiles(PACK.id, [BELL]);

	const first = await opened(PACK);

	expect(first.saved()?.stored).toHaveLength(1);
	newBrowser();

	const second = await opened();

	await second.open();
	expect(icons(second)).toEqual(['bell']);

	await Bun.sleep(2);
	edit(second.studio.iconPack, (draft) => {
		draft.icons.lock = packedFile('lock.png', new Uint8Array([9]));
	});
	second.workspace.saveNow();
	expect(second.saved()?.stored).toBeUndefined();
	await second.cloud.sync();
	expect(second.saved()?.stored?.length).toBeGreaterThan(0);

	hearPackFiles({ key: `astral.playground.files.${PACK.id}`, from: 'test' });
	await first.cloud.sync();
	expect(icons(first)).toEqual(['bell', 'lock']);
	expect(first.workspace.dirty).toBe(false);
});

test('a studio whose service keeps no files yet still syncs', async () => {
	service.mode = 'old';
	writePackFiles(PACK.id, [BELL]);

	const { cloud, saved } = await opened(PACK);

	expect(cloud.status.kind).toBe('synced');
	expect(saved()?.stored).toBeUndefined();
	expect(service.state?.collections[0].plugins).toHaveLength(1);
});

test('a pack that no longer fits stays here, and the account says so', async () => {
	service.mode = 'full';
	writePackFiles(PACK.id, [BELL]);

	const { cloud, saved } = await opened(PACK);

	expect(cloud.status).toMatchObject({
		kind: 'synced',
		note: 'The files of Icons stay in this browser. No room.',
	});
	expect(saved()?.stored).toBeUndefined();
});

test('files that cannot be fetched are not taken for an empty pack', async () => {
	writePackFiles(PACK.id, [BELL]);
	await opened(PACK);
	newBrowser();

	const second = await opened();

	service.mode = 'broken';
	void second.open();
	await Bun.sleep(20);
	expect(second.workspace.dialogs.active?.title).toBe("Couldn't open Icons");
	expect(second.projects.open?.addon).not.toBe(PACK.id);
});

test('files the account lost are stored again', async () => {
	writePackFiles(PACK.id, [BELL]);

	const { saved } = await opened(PACK);
	const stored = saved();

	service.files.clear();
	await opened(stored);
	expect([...service.files.keys()]).toEqual(stored?.stored ?? []);
});

test('a shared pack opens from its link, and a link that ended says nothing is there', async () => {
	const { workspace } = await opened();
	const content = {
		kind: 'icon-pack' as const,
		name: 'Icons',
		source: PACK.source,
		files: [BELL],
	};
	const { document, packed } = await hostedAddon(content);

	expect((await workspace.packs.share(document, packed))?.id).toBe('one');

	const shared = await readHosted('#s=one');

	expect(shared).toMatchObject({ title: 'Icons', kind: 'icon-pack', source: PACK.source });
	expect(shared?.files).toEqual([BELL]);
	expect(await readHosted('#s=other')).toBeUndefined();
});

test('a plugin with a picture opens from its link, offline until someone lets it go online', async () => {
	const { document, packed } = await hostedAddon({
		kind: 'plugin',
		name: 'Sprout',
		source: 'x()',
		files: [{ name: 'assets/sprout.png', bytes: new Uint8Array([7]) }],
		modules: { 'lib/a.lua': 'return 1' },
	});

	for (const { hash, bytes } of packed) {
		service.files.set(hash, bytes);
	}

	service.shares.set('sprout', { document });
	location.hash = '#s=sprout';

	const { session, workspace } = await opened();

	expect(workspace.title).toBe('Sprout');
	expect(session.files).toEqual({ 'lib/a.lua': 'return 1' });
	expect(session.media).toEqual([{ name: 'assets/sprout.png', bytes: new Uint8Array([7]) }]);
	expect(session.fromLink).toBe(true);
});
