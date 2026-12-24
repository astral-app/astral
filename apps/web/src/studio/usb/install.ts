import type { Apk } from './apks';
import { eachChunk, readAll, run, type Dial } from './wire';

const FAILURES: [RegExp, string][] = [
	[
		/INSTALL_FAILED_UPDATE_INCOMPATIBLE|signatures do not match/,
		'Another Discord is installed, maybe in a work profile, Secure Folder or second user. Uninstall it on the phone, then install again. That signs you out of Discord.',
	],
	[
		/INSTALL_FAILED_NO_MATCHING_ABIS|INSTALL_FAILED_OLDER_SDK/,
		'astral needs Android 9 or newer and a 64-bit ARM phone.',
	],
	[
		/INSTALL_FAILED_VERSION_DOWNGRADE/,
		'The phone has a newer version of this app. Choose the newest release.',
	],
	[/INSTALL_FAILED_INSUFFICIENT_STORAGE/, 'The phone has too little free storage.'],
	[
		/INSTALL_FAILED_USER_RESTRICTED|INSTALL_FAILED_VERIFICATION_FAILURE/,
		'The phone refused an install over USB. Allow it in the developer options, or in the question the phone shows.',
	],
];

/**
 * Says what to do about an install the phone refused.
 * @param answer What Android's package manager printed.
 * @returns The advice, or Android's own words when there is none.
 */
export function installFailure(answer: string): string {
	return (
		FAILURES.find(([pattern]) => pattern.test(answer))?.[1] ??
		`The phone refused the install: ${answer.trim() || 'it gave no reason'}`
	);
}

function succeeded(answer: string): string {
	if (!answer.startsWith('Success')) {
		throw new Error(installFailure(answer));
	}

	return answer;
}

async function sendApk(
	dial: Dial,
	session: string,
	apk: Apk,
	index: number,
	sent: (bytes: number) => void,
) {
	const wire = await dial(
		`exec:cmd package install-write -S ${apk.size} ${session} ${index}.apk -`,
	);
	const answered = readAll(wire.readable);
	const writer = wire.writable.getWriter();

	writer.closed.catch(() => undefined);

	const stopped = await eachChunk(await apk.open(), async (chunk) => {
		await writer.write(chunk);
		sent(chunk.length);
	}).catch((error: unknown) => error);
	const answer = new TextDecoder().decode(await answered);

	if (stopped && !answer) {
		throw stopped;
	}

	succeeded(answer);
}

/**
 * Installs the parts of one app in one go, as `adb install-multiple` does.
 * @param dial How to reach the phone.
 * @param apks The app's APKs.
 * @param progress Called with the share sent so far, from 0 to 1.
 */
export async function install(dial: Dial, apks: Apk[], progress: (share: number) => void) {
	const total = apks.reduce((sum, { size }) => sum + size, 0);
	const created = succeeded(await run(dial, `cmd package install-create -r -S ${total}`));
	const session = /\[(\d+)\]/.exec(created)?.[1];
	let sent = 0;

	if (!session) {
		throw new Error(installFailure(created));
	}

	try {
		for (const [index, apk] of apks.entries()) {
			await sendApk(dial, session, apk, index, (bytes) => {
				sent += bytes;
				progress(sent / total);
			});
		}
	} catch (error) {
		await run(dial, `cmd package install-abandon ${session}`).catch(() => undefined);
		throw error;
	}

	succeeded(await run(dial, `cmd package install-commit ${session}`));
}
