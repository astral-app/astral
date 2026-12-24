import { joined } from './wire';

/** One picture of an H.264 stream, with the settings that came before it. */
export type Picture = { data: Uint8Array<ArrayBuffer>; key: boolean; codec?: string };

const START = Uint8Array.of(0, 0, 0, 1);
const TYPE_MASK = 0x1f;
const SLICE = 1;
const KEY_SLICE = 5;
const SETTINGS = 7;
const FIRST_SLICE = 0x80;
const HEADER = 2;

function startsIn(bytes: Uint8Array): number[] {
	const starts: number[] = [];

	for (let at = bytes.indexOf(1, 2); at >= 0; at = bytes.indexOf(1, at + 1)) {
		if (bytes[at - 1] === 0 && bytes[at - 2] === 0) {
			starts.push(at + 1);
		}
	}

	return starts;
}

function withoutTrailingZeros(unit: Uint8Array): Uint8Array {
	const last = unit.findLastIndex((byte) => byte !== 0);

	return unit.subarray(0, last + 1);
}

function typeOf(unit: Uint8Array): number {
	return (unit[0] ?? 0) & TYPE_MASK;
}

function isPicture(unit: Uint8Array): boolean {
	return typeOf(unit) >= SLICE && typeOf(unit) <= KEY_SLICE;
}

function continuesPicture(unit: Uint8Array): boolean {
	return isPicture(unit) && ((unit[1] ?? 0) & FIRST_SLICE) === 0;
}

function codecOf(settings: Uint8Array): string {
	const hex = [...settings.subarray(1, 4)].map((byte) => byte.toString(16).padStart(2, '0'));

	return `avc1.${hex.join('')}`;
}

/** Cuts the H.264 byte stream Android's `screenrecord` writes into pictures a decoder takes. */
export class PictureCutter {
	private rest: Uint8Array = new Uint8Array();
	private units: Uint8Array[] = [];

	/**
	 * Takes the next bytes of the stream.
	 * @param chunk The bytes, cut anywhere.
	 * @returns The pictures they finish.
	 */
	push(chunk: Uint8Array): Picture[] {
		const bytes = joined([this.rest, chunk]);
		const starts = startsIn(bytes);
		const last = starts.at(-1);

		if (last === undefined) {
			this.rest = bytes;

			return [];
		}

		this.rest = bytes.subarray(last - 3);

		const finished = starts
			.slice(0, -1)
			.map((start, index) =>
				withoutTrailingZeros(bytes.subarray(start, (starts[index + 1] ?? 0) - 3)),
			)
			.flatMap((unit) => this.add(unit));
		const next = bytes.subarray(last);

		return next.length >= HEADER && !continuesPicture(next)
			? [...finished, ...this.finish()]
			: finished;
	}

	/**
	 * Finishes the picture that waits for what follows, once the stream has gone quiet.
	 * @returns The picture, if one waits.
	 */
	flush(): Picture[] {
		const start = startsIn(this.rest)[0];
		const waiting = start === undefined ? undefined : this.rest.subarray(start);

		this.rest = new Uint8Array();

		return [
			...(waiting && waiting.length > 0 ? this.add(withoutTrailingZeros(waiting)) : []),
			...this.finish(),
		];
	}

	private add(unit: Uint8Array): Picture[] {
		const finished = this.units.some(isPicture) && !continuesPicture(unit) ? this.finish() : [];

		if (unit.length > 0) {
			this.units.push(unit.slice());
		}

		return finished;
	}

	private finish(): Picture[] {
		if (!this.units.some(isPicture)) {
			return [];
		}

		const { units } = this;
		const settings = units.find((unit) => typeOf(unit) === SETTINGS);

		this.units = [];

		return [
			{
				data: joined(units.flatMap((unit) => [START, unit])),
				key: units.some((unit) => typeOf(unit) === KEY_SLICE),
				codec: settings && codecOf(settings),
			},
		];
	}
}
