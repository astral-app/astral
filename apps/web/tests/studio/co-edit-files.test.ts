import { expect, test } from 'bun:test';

import { startCoEdit } from '~/studio/co-edit/sync';
import type { PluginFiles } from '~/studio/workspace/plugin-files';

class Channel extends EventTarget {
	readyState = 'open';
	other?: Channel;

	send(data: Uint8Array<ArrayBuffer>) {
		const copy = data.slice().buffer;

		queueMicrotask(() =>
			this.other?.dispatchEvent(new MessageEvent('message', { data: copy })),
		);
	}

	close() {
		this.readyState = 'closed';
	}
}

async function studio(channel: Channel, host: boolean, files: PluginFiles) {
	const state = { files };
	const session = await startCoEdit(channel as unknown as RTCDataChannel, {
		host,
		files: () => state.files,
		apply: (next) => (state.files = next),
		ended: () => undefined,
	});

	return {
		state,
		edit(next: PluginFiles) {
			state.files = next;
			session.changed(next);
		},
	};
}

const settled = () => new Promise((resolve) => setTimeout(resolve, 20));

test('files added, edited and deleted in one studio reach the other', async () => {
	const [left, right] = [new Channel(), new Channel()];

	left.other = right;
	right.other = left;

	const guest = await studio(right, false, { 'main.lua': 'old' });
	const host = await studio(left, true, { 'main.lua': 'print(1)', 'lib/a.lua': 'return 1' });

	await settled();
	expect(guest.state.files).toEqual({ 'main.lua': 'print(1)', 'lib/a.lua': 'return 1' });

	guest.edit({ ...guest.state.files, 'lib/a.lua': 'return 2', 'lib/b.lua': 'return 3' });
	await settled();
	expect(host.state.files).toEqual(guest.state.files);

	host.edit({ 'main.lua': 'print(1)', 'lib/b.lua': 'return 3' });
	await settled();
	expect(guest.state.files).toEqual({ 'main.lua': 'print(1)', 'lib/b.lua': 'return 3' });
});
