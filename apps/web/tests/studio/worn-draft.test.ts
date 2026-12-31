import { expect, test } from 'bun:test';

import { changesBetween, WornDraft, type DraftFiles } from '~/studio/worn-draft';

const encoder = new TextEncoder();

function files(entries: Record<string, string>): DraftFiles {
	return new Map(Object.entries(entries).map(([path, text]) => [path, encoder.encode(text)]));
}

/** A phone that keeps what it is sent, as `crates/core/src/plugins/worn_draft.rs` does. */
class Phone {
	held = new Map<string, string>();
	worn: string[] | undefined;
	asked: string[] = [];
	gone = false;

	answer = async (body: string): Promise<Response> => {
		if (this.gone) {
			throw new TypeError('no phone');
		}

		const request = JSON.parse(body) as {
			files?: { path: string; start?: number; data?: string }[];
			wear?: string[];
			stop?: boolean;
		};

		if (request.stop) {
			this.held.clear();
			this.worn = undefined;
		}

		for (const { path, start = 0, data } of request.files ?? []) {
			this.asked.push(path);

			if (data === undefined) {
				this.held.delete(path);
			} else {
				const before = start === 0 ? '' : (this.held.get(path) ?? '');

				expect(before.length).toBe(start);
				this.held.set(path, before + atob(data));
			}
		}

		this.worn = request.wear ?? this.worn;

		return Response.json({ worn: this.worn !== undefined });
	};
}

test('only what changed is sent, and the phone then shows it', () => {
	const before = files({
		'theme.toml': 'a',
		'icon-pack/manifest.toml': 'm',
		'icon-pack/icons/x.png': '1',
	});
	const after = files({ 'theme.toml': 'b', 'icon-pack/manifest.toml': 'm' });

	expect(changesBetween(before, before)).toEqual([]);
	expect(changesBetween(before, after)).toEqual([
		{
			files: [
				{ path: 'icon-pack/icons/x.png' },
				{ path: 'theme.toml', start: 0, data: btoa('b') },
			],
			wear: ['theme', 'icon-pack'],
		},
	]);
});

test('a font larger than a request arrives whole', async () => {
	const phone = new Phone();
	const worn = new WornDraft(phone.answer, () => undefined);
	const font = 'f'.repeat(2_500_000);

	await worn.start(files({ 'font-pack/manifest.toml': 'm', 'font-pack/fonts/a.ttf': font }));
	expect(phone.held.get('font-pack/fonts/a.ttf')).toBe(font);
	expect(phone.worn).toEqual(['font-pack']);
	await worn.stop();
	expect(phone.worn).toBeUndefined();
	expect(phone.held.size).toBe(0);
});

test('an edit sends one file, and a phone that restarted ends the draft', async () => {
	const phone = new Phone();
	const told: string[] = [];
	const worn = new WornDraft(phone.answer, (problem) => told.push(problem));

	await worn.start(files({ 'theme.toml': 'a', 'icon-pack/manifest.toml': 'm' }));
	phone.asked = [];
	worn.changed(async () => files({ 'theme.toml': 'b', 'icon-pack/manifest.toml': 'm' }));
	await Bun.sleep(450);
	expect(phone.asked).toEqual(['theme.toml']);

	phone.gone = true;
	worn.changed(async () => files({ 'theme.toml': 'c', 'icon-pack/manifest.toml': 'm' }));
	await Bun.sleep(450);
	expect(worn.on).toBe(false);
	expect(told).toHaveLength(1);
	expect(told[0]).toContain('Lost the phone');
});
