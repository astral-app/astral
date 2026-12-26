import wasm from '../../../../target/studio/app-check.wasm?url&inline';

type Exports = {
	memory: WebAssembly.Memory;
	app_check_alloc: (size: number) => number;
	app_check_open: (length: number) => void;
	app_check_supply: (offset: number, pointer: number, length: number) => void;
	app_check_step: (now: number) => number;
	app_check_result_length: () => number;
};
type Step = {
	wants?: { offset: number; length: number };
	report?: AppReport;
	failed?: string;
};

export type AppFinding = { level: 'stops' | 'loses' | 'good'; title: string; detail: string };
export type AppReport = {
	name: string;
	version: string;
	bundle_id: string;
	signed: boolean;
	team: string | null;
	expires: number | null;
	findings: AppFinding[];
};

const decoder = new TextDecoder();
const SECOND = 1000;

/**
 * Checks a signed `.ipa` in the browser: the file is read in parts and never leaves the device.
 * @param file The file.
 * @returns What will and won't work, or throws what makes the file unreadable.
 */
export async function checkApp(file: Blob): Promise<AppReport> {
	const bytes = Uint8Array.fromBase64(wasm.slice(wasm.indexOf(',') + 1));
	const { instance } = await WebAssembly.instantiate(bytes);
	const check = instance.exports as Exports;
	check.app_check_open(file.size);

	for (;;) {
		const pointer = check.app_check_step(Date.now() / SECOND);
		const length = check.app_check_result_length();
		const text = decoder.decode(new Uint8Array(check.memory.buffer, pointer, length));
		const step = JSON.parse(text) as Step;

		if (step.report) {
			return step.report;
		}

		if (!step.wants) {
			throw new Error(step.failed);
		}

		const { offset, length: wanted } = step.wants;
		const part = new Uint8Array(await file.slice(offset, offset + wanted).arrayBuffer());
		const place = check.app_check_alloc(part.length);
		new Uint8Array(check.memory.buffer, place, part.length).set(part);
		check.app_check_supply(offset, place, part.length);
	}
}
