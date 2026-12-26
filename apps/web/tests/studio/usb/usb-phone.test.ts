import { expect, mock, test } from 'bun:test';

import { apksIn } from '../../../src/studio/usb/apks';
import { phoneOver } from '../../../src/studio/usb/connect';
import { installFailure } from '../../../src/studio/usb/install';
import { joined } from '../../../src/studio/usb/wire';
import { fakePhone, type Serve } from './fake-phone';

mock.module('~/studio/engine/engine', () => ({
	engine: {
		tool: (_name: string, [, , body]: string[]) => ({ method: 'PUT', route: '/plugin', body }),
	},
}));

function phoneWith(serve: Serve) {
	return phoneOver('serial', 'Test phone', fakePhone(serve));
}

function textOf(chunks: Uint8Array[]): string {
	return new TextDecoder().decode(joined(chunks));
}

async function bundle(): Promise<File> {
	const directory = `${process.env.TMPDIR ?? '/tmp'}/astral-usb-${crypto.randomUUID()}`;

	await Bun.write(`${directory}/base.apk`, 'base '.repeat(40_000));
	await Bun.write(`${directory}/split.apk`, 'split');
	await Bun.$`cd ${directory} && zip -q -X astral.apks ./base.apk && zip -q -0 -X astral.apks ./split.apk`;

	const bytes = await Bun.file(`${directory}/astral.apks`).arrayBuffer();

	await Bun.$`rm -r ${directory}`;

	return new File([bytes], 'astral.apks');
}

test('requests reach astral through the cable with the pairing code', async () => {
	const heads: string[] = [];
	const phone = await phoneWith((service, { received, answer, end }) => {
		const request = textOf(received);
		const length = Number(/Content-Length: (\d+)/.exec(request)?.[1] ?? Number.NaN);

		if (service === 'tcp:9324' && request.split('\r\n\r\n')[1]?.length === length) {
			heads.push(request);
			answer('HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n{"ok"');
			answer(':true}');
			end();
		}
	});

	expect(phone.open).toBe(false);
	await phone.pair('abcd-1234');
	expect(phone.open).toBe(true);

	const reply = await phone.fetch('/push', {
		method: 'POST',
		body: JSON.stringify({ manifest: 'm', main: 'x' }),
	});

	expect(await reply.json()).toEqual({ ok: true });
	expect(heads[0]).toStartWith('GET /status HTTP/1.1');
	expect(heads[1]).toStartWith('PUT /plugin HTTP/1.1');
	expect(heads[1]).toContain('X-Astral-Pairing: ABCD1234');
});

test('a wrong pairing code is not kept', async () => {
	const phone = await phoneWith((_, { received, answer, end }) => {
		if (received.length > 0) {
			answer('HTTP/1.1 401 Error\r\n\r\n{"error":"pairing code missing or wrong"}');
			end();
		}
	});

	await expect(phone.pair('nope')).rejects.toThrow('pairing code missing or wrong');
	expect(phone.open).toBe(false);
});

test('an APKS bundle installs in one session, whole and in order', async () => {
	const written = new Map<string, number>();
	const commands: string[] = [];
	const shares: number[] = [];
	const phone = await phoneWith((service, { received, answer, end }) => {
		const size = Number(/install-write -S (\d+)/.exec(service)?.[1]);

		if (received.length === 0) {
			commands.push(service);
		}

		if (service.includes('install-create')) {
			answer('Success: created install session [77]\n');
			end();
		} else if (size && joined(received).length === size) {
			written.set(service, size);
			answer(`Success: streamed ${size} bytes\n`);
			end();
		} else if (service.includes('install-commit')) {
			answer('Success\n');
			end();
		}
	});
	const apks = await apksIn(await bundle());

	await phone.install(apks, (share) => shares.push(share));

	expect(apks.map(({ name, size }) => [name, size])).toEqual([
		['base.apk', 200_000],
		['split.apk', 5],
	]);
	expect(commands).toEqual([
		'exec:cmd package install-create -r -S 200005',
		'exec:cmd package install-write -S 200000 77 0.apk -',
		'exec:cmd package install-write -S 5 77 1.apk -',
		'exec:cmd package install-commit 77',
	]);
	expect(shares.at(-1)).toBe(1);
});

test('a refused install says what to do and leaves no session behind', async () => {
	const commands: string[] = [];
	const phone = await phoneWith((service, { answer, end }) => {
		commands.push(service);
		answer(
			service.includes('create')
				? 'Success: created install session [5]'
				: 'Failure [INSTALL_FAILED_INSUFFICIENT_STORAGE]',
		);
		end();
	});
	const file = new File(['apk'], 'astral-module.apk');

	await expect(phone.install(await apksIn(file), () => undefined)).rejects.toThrow(
		'free storage',
	);
	expect(commands.at(-1)).toBe('exec:cmd package install-abandon 5');
	expect(installFailure('Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE: x]')).toContain(
		'Another Discord',
	);
	expect(installFailure('Failure [ODD]')).toContain('ODD');
});

test('a file that is no bundle is refused', async () => {
	await expect(apksIn(new File(['no'], 'astral.apks'))).rejects.toThrow('not an APKS bundle');
});

test('a tap lands where the picture shows it, however the phone is held', async () => {
	const commands: string[] = [];
	const phone = await phoneWith((service, { answer, end }) => {
		commands.push(service);
		answer('Physical size: 1440x3120\nOverride size: 1080x2340\n');
		end();
	});

	await phone.tap(0.5, 0.25, false);
	await phone.tap(0.5, 0.25, true);

	expect(commands.filter((command) => command.includes('tap'))).toEqual([
		'exec:input tap 540 585',
		'exec:input tap 1170 270',
	]);
});
