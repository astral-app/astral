import type { PhoneEffect, SimulatedPhone } from './engine/phone';
import type { Difference, Part, Step } from './engine/rust/phone-together.gen';

/** The parts of a phone that moving together needs. */
export type TogetherPhone = Pick<SimulatedPhone, 'on' | 'tool' | 'onEffect' | 'onFrame'>;

/** One of the phones that move together. */
export type Companion = {
	platform: 'ios' | 'android';
	locale: string;
	phone: TogetherPhone;
	plugin: () => string;
};

/** The first thing the addon shows on only one of the two phones of a language, and the step it came with. */
export type Parting = { step: string; difference: Difference };

/** What moving together found: partings by language, and what each phone could not do by its place in the list. */
export type TogetherNews = {
	partings: Record<string, Parting>;
	missed: Record<number, string>;
};

const QUIET_MS = 300;
const LONGEST_MS = 3000;
const POLL_MS = 50;
const AT_START = 'at the start';

function pause(ms: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, ms));
}

function nameOf(step: Step): string {
	return step.label
		? `${step.deed.kind.replaceAll('_', ' ')} "${step.label}"`
		: step.deed.kind.replaceAll('_', ' ');
}

/** Repeats what is done on one phone on all the others, and tells where the addon differs between iOS and Android. */
export class Together {
	private news: TogetherNews = { partings: {}, missed: {} };
	private waiting: { from: number; step: Step }[] = [];
	private busy?: Promise<void>;
	private lastFrame = 0;
	private stopped = false;
	private stops: (() => void)[] = [];

	/**
	 * @param companions The phones.
	 * @param listener Receives what was found so far, whenever that changes.
	 */
	constructor(
		private companions: Companion[],
		private listener: (news: TogetherNews) => void,
	) {
		this.stops = companions.flatMap(({ phone }, index) => [
			phone.onEffect((effect) => this.hear(index, effect)),
			phone.onFrame(() => (this.lastFrame = performance.now())),
		]);
	}

	/** Makes the phones that are on tell what is done on them. Call it again when one was turned on. */
	async lead() {
		await Promise.all(this.running().map((phone) => this.leading(phone, true)));
		this.work(AT_START);
	}

	/** Lets every phone go its own way again. */
	stop() {
		this.stopped = true;
		this.stops.forEach((stop) => stop());
		this.running().forEach((phone) => void this.leading(phone, false));
	}

	/** @returns A promise for the moment nothing is left to repeat or compare. */
	async settled() {
		while (this.busy) {
			await this.busy;
		}
	}

	private running(): TogetherPhone[] {
		return this.companions.map(({ phone }) => phone).filter((phone) => phone.on);
	}

	private leading(phone: TogetherPhone, on: boolean): Promise<unknown> {
		return phone.tool('phone_together', { command: 'lead', on }).catch(() => undefined);
	}

	private hear(from: number, effect: PhoneEffect) {
		if (effect.kind === 'step') {
			const { deed, label } = effect as unknown as Step;

			this.waiting.push({ from, step: { deed, label } });
			this.work(nameOf({ deed, label }));
		}
	}

	private work(step: string) {
		this.busy ??= this.catchUp(step).finally(() => {
			this.busy = undefined;
		});
	}

	private async catchUp(started: string) {
		let step = started;

		while (!this.stopped) {
			const next = this.waiting.shift();

			if (next) {
				step = nameOf(next.step);
				await this.repeat(next.from, next.step);
				continue;
			}

			await this.quiet();

			if (this.waiting.length === 0) {
				await this.compare(step);

				if (this.waiting.length === 0) {
					return;
				}
			}
		}
	}

	private async repeat(from: number, step: Step) {
		const { locale } = this.companions[from];

		await Promise.all(
			this.companions.map(async (companion, index) => {
				if (index === from || !companion.phone.on) {
					return;
				}

				try {
					await companion.phone.tool('phone_together', {
						command: 'follow',
						step,
						same_language: companion.locale === locale,
					});
				} catch (error) {
					this.news = {
						...this.news,
						missed: { ...this.news.missed, [index]: (error as Error).message },
					};
					this.tell();
				}
			}),
		);
	}

	private async quiet() {
		const until = performance.now() + LONGEST_MS;

		do {
			await pause(POLL_MS);
		} while (
			!this.stopped &&
			performance.now() < until &&
			performance.now() - this.lastFrame < QUIET_MS
		);
	}

	private async compare(step: string) {
		const partings: TogetherNews['partings'] = {};

		for (const left of this.companions.filter(({ platform }) => platform === 'ios')) {
			const right = this.companions.find(
				(other) => other.platform === 'android' && other.locale === left.locale,
			);
			const difference = right && (await this.differenceOf(left, right));

			if (difference) {
				partings[left.locale] = {
					step: this.news.partings[left.locale]?.step ?? step,
					difference,
				};
			}
		}

		this.news = { ...this.news, partings };
		this.tell();
	}

	private async differenceOf(left: Companion, right: Companion): Promise<Difference | null> {
		if (!left.phone.on || !right.phone.on) {
			return null;
		}

		const [mine, theirs] = await Promise.all(
			[left, right].map(({ phone, plugin }) =>
				phone
					.tool('phone_together', { command: 'added', plugin: plugin() })
					.catch(() => null),
			),
		);

		return mine && theirs
			? left.phone.tool('together_compare', {
					left: mine,
					right: theirs,
					same_language: true,
				})
			: null;
	}

	private tell() {
		if (!this.stopped) {
			this.listener(this.news);
		}
	}
}

function describePart(part: Part | null): string {
	if (!part) {
		return 'nothing there';
	}

	const words = part.text || part.label;
	const kind = part.pressable ? 'button' : part.kind;

	return words ? `${kind} "${words}"` : kind;
}

/**
 * Says how the addon differs between the two platforms.
 * @param parting What was found.
 * @returns One sentence per fact.
 */
export function describeParting({ step, difference }: Parting): string[] {
	const { left, right, call, anchor } = difference;
	const place = anchor ? ` at ${anchor}` : '';
	const sentences = [
		`Differs since ${step}${place}: iOS has ${describePart(left)}, Android has ${describePart(right)}.`,
	];

	if (call) {
		sentences.push(
			`${call.call} was answered "${call.left}" on iOS and "${call.right}" on Android.`,
		);
	}

	return sentences;
}

