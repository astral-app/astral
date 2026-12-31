import wasm from '../../../../target/studio/app-check.wasm?url&inline';

import { recipeOffers } from './app-recipes';

type Exports = {
	memory: WebAssembly.Memory;
	app_check_alloc: (size: number) => number;
	app_check_open: (length: number) => void;
	app_check_supply: (offset: number, pointer: number, length: number) => void;
	app_check_offer: (pointer: number, length: number) => number;
	app_check_step: (now: number) => number;
	app_check_compare: () => number;
	app_check_result_length: () => number;
};
type Step = {
	wants?: { offset: number; length: number };
	report?: AppReport;
	compared?: AppComparison;
	failed?: string;
};

export type AppFinding = { level: 'stops' | 'loses' | 'good'; title: string; detail: string };
export type AppReport = {
	name: string;
	version: string;
	astral: string | null;
	bundle_id: string;
	signed: boolean;
	team: string | null;
	expires: number | null;
	findings: AppFinding[];
};
/** How a signed app differs from the astral release it says it is. */
export type AppComparison = {
	changed: { file: string; how: string[] }[];
	added: string[];
	missing: string[];
};
export type CheckedApp = {
	report: AppReport;
	compare: (progress: (read: number) => void) => Promise<AppComparison | undefined>;
};

const decoder = new TextDecoder();
const SECOND = 1000;

function place(check: Exports, bytes: Uint8Array): number {
	const pointer = check.app_check_alloc(bytes.length);
	new Uint8Array(check.memory.buffer, pointer, bytes.length).set(bytes);

	return pointer;
}

/**
 * Repeats a step of the check until it has an answer, reading the parts of the file it asks for.
 * @param check The module.
 * @param file The file.
 * @param go The step.
 * @param progress Hears how much of the file was read, from 0 to 1.
 * @returns The answer, or throws what makes the file unreadable.
 */
async function finish(
	check: Exports,
	file: Blob,
	go: () => number,
	progress?: (read: number) => void,
): Promise<Step> {
	for (;;) {
		const pointer = go();
		const length = check.app_check_result_length();
		const text = decoder.decode(new Uint8Array(check.memory.buffer, pointer, length));
		const step = JSON.parse(text) as Step;

		if (!step.wants) {
			if (step.failed) {
				throw new Error(step.failed);
			}

			return step;
		}

		const { offset, length: wanted } = step.wants;
		progress?.(offset / file.size);
		const part = new Uint8Array(await file.slice(offset, offset + wanted).arrayBuffer());
		check.app_check_supply(offset, place(check, part), part.length);
	}
}

/**
 * Checks a signed `.ipa` in the browser: the file is read in parts and never leaves the device.
 * @param file The file.
 * @returns What will and won't work, and a way to compare the app with its release. Throws what makes the file unreadable.
 */
export async function checkApp(file: Blob): Promise<CheckedApp> {
	const bytes = Uint8Array.fromBase64(wasm.slice(wasm.indexOf(',') + 1));
	const { instance } = await WebAssembly.instantiate(bytes);
	const check = instance.exports as Exports;
	check.app_check_open(file.size);
	const { report } = await finish(check, file, () => check.app_check_step(Date.now() / SECOND));

	if (!report) {
		throw new Error("This file can't be checked.");
	}

	return {
		report,
		async compare(progress) {
			const offers = report.astral ? await recipeOffers(report.astral) : [];
			const signed = offers.filter((offer) =>
				check.app_check_offer(place(check, offer), offer.length),
			);

			if (signed.length === 0) {
				return undefined;
			}

			const { compared } = await finish(check, file, check.app_check_compare, progress);

			return compared;
		},
	};
}
