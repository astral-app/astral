const SCROLL_FRAMES = 180;
const SCROLL_STEP = 48;
const SWITCH_FRAMES = 60;
const ROUNDS = 3;
const READY_MS = 60_000;
const PERCENTILE = 0.95;
const QUIET_FRAMES = 60;
const QUIET_MS = 4;
const QUIET_WITHIN_MS = 20_000;

const BACK = '[data-phoenix-id="nav.back"], [data-phoenix-id="Back"]';

type Kind = 'scroll' | 'switch';

export type FrameReport = {
	kind: Kind;
	frames: number;
	median: number;
	high: number;
	worst: number;
};

/**
 * Sums up how long frames kept the page busy.
 * @param kind What was going on.
 * @param costs Milliseconds per frame.
 * @returns The median, the 95th percentile and the worst frame.
 */
export function summed(kind: Kind, costs: number[]): FrameReport {
	const sorted = [...costs].sort((left, right) => left - right);
	const at = (share: number) =>
		sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))] ?? 0;

	return {
		kind,
		frames: sorted.length,
		median: at(0.5),
		high: at(PERCENTILE),
		worst: sorted.at(-1) ?? 0,
	};
}

/** Runs some work in the next frame and answers how long that frame's scripts, layout and paint took. */
function frame(work: () => void = () => {}): Promise<number> {
	return new Promise((resolve) => {
		requestAnimationFrame(() => {
			const started = performance.now();
			const { port1, port2 } = new MessageChannel();

			port1.onmessage = () => resolve(performance.now() - started);
			work();
			port2.postMessage(null);
		});
	});
}

async function until<T>(find: () => T | undefined | null): Promise<T> {
	const deadline = performance.now() + READY_MS;

	while (performance.now() < deadline) {
		const found = find();

		if (found) {
			return found;
		}

		await frame();
	}

	throw new Error('The phone never got there');
}

/** Lets the studio finish loading, which is not what scrolling costs. */
async function untilQuiet(): Promise<void> {
	const deadline = performance.now() + QUIET_WITHIN_MS;
	let quiet = 0;

	while (quiet < QUIET_FRAMES && performance.now() < deadline) {
		quiet = (await frame()) < QUIET_MS ? quiet + 1 : 0;
	}
}

function tallest(): Element | undefined {
	const scrollers = [
		...document.querySelectorAll('.phoenix-screen *, .phoenix-gpu-scroller'),
	].filter(
		(element) =>
			element.scrollHeight > element.clientHeight * 1.5 &&
			/auto|scroll/.test(getComputedStyle(element).overflowY),
	);

	return scrollers.sort((left, right) => right.scrollHeight - left.scrollHeight)[0];
}

function press(element: Element) {
	const { left, top, width, height } = element.getBoundingClientRect();
	const at = {
		bubbles: true,
		composed: true,
		isPrimary: true,
		pointerId: 1,
		clientX: left + width / 2,
		clientY: top + height / 2,
	};

	element.dispatchEvent(new PointerEvent('pointerdown', { ...at, buttons: 1 }));
	element.dispatchEvent(new PointerEvent('pointerup', at));
}

async function scrolling(): Promise<number[]> {
	const list = await until(tallest);
	const costs: number[] = [];

	for (let index = 0; index < SCROLL_FRAMES; index += 1) {
		const way = index < SCROLL_FRAMES / 2 ? -SCROLL_STEP : SCROLL_STEP;

		costs.push(await frame(() => list.scrollBy({ top: way, behavior: 'instant' })));
	}

	return costs;
}

async function switching(round: number): Promise<number[]> {
	const costs: number[] = [];

	press(await until(() => document.querySelector(BACK)));

	for (let index = 0; index < SWITCH_FRAMES; index += 1) {
		costs.push(await frame());
	}

	const channels = await until(() => {
		const found = document.querySelectorAll('[data-phoenix-id^="navigation.channel:"]');

		return found.length > 1 ? found : undefined;
	});

	press(channels[round % channels.length]!);

	for (let index = 0; index < SWITCH_FRAMES; index += 1) {
		costs.push(await frame());
	}

	return costs;
}

/**
 * Scrolls the open chat and switches channels, timing every frame, and sends the result to whoever asked.
 * @param receiver Where the report goes.
 */
export async function measureFrames(receiver: string): Promise<void> {
	const scrolls: number[] = [];
	const switches: number[] = [];
	let problem: string | undefined;

	try {
		await until(tallest);
		await untilQuiet();

		for (let round = 0; round < ROUNDS; round += 1) {
			scrolls.push(...(await scrolling()));
		}

		for (let round = 0; round < ROUNDS; round += 1) {
			switches.push(...(await switching(round)));
		}
	} catch (error) {
		problem = error instanceof Error ? error.message : String(error);
	}

	await fetch(receiver, {
		method: 'POST',
		mode: 'no-cors',
		body: JSON.stringify({
			browser: navigator.userAgent,
			drawing: document.querySelector('.phoenix-gpu-scroller') ? 'webgpu' : 'dom',
			problem,
			reports: [summed('scroll', scrolls), summed('switch', switches)],
		}),
	});
}
