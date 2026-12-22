const QUOTED = /(["'])((?:(?!\1)[^\\\n]|\\.)+)\1/g;
const PREFIX_MARK = '*';

export type PickedView = {
	identifier: string | null;
	label: string | null;
	path: string[];
	frame: [number, number, number, number];
	kind?: string | null;
};

export type HookMatch = { line: number; identifier: string };

function names(quoted: string, identifier: string): boolean {
	return quoted.endsWith(PREFIX_MARK)
		? quoted.length > 1 && identifier.startsWith(quoted.slice(0, -1))
		: quoted === identifier;
}

/**
 * Finds the first source line that names one of a view's identifiers, the innermost first.
 * @param source The open addon's source.
 * @param identifiers The view's identifiers, from the view outwards.
 * @returns The 1-based line and the identifier it names.
 */
export function hookLine(source: string, identifiers: readonly string[]): HookMatch | undefined {
	const lines = source.split('\n');

	for (const identifier of identifiers) {
		for (const [index, text] of lines.entries()) {
			for (const quoted of text.matchAll(QUOTED)) {
				if (names(quoted[2] ?? '', identifier)) {
					return { line: index + 1, identifier };
				}
			}
		}
	}

	return undefined;
}

/**
 * Turns a click on the mirrored screen into a point on the phone's screen.
 * @param bounds The canvas's box on the page.
 * @param x The click's page x.
 * @param y The click's page y.
 * @returns The point as fractions of the phone's width and height.
 */
export function screenFraction(
	bounds: { left: number; top: number; width: number; height: number },
	x: number,
	y: number,
): { x: number; y: number } | undefined {
	if (bounds.width <= 0 || bounds.height <= 0) {
		return undefined;
	}

	const fractionX = (x - bounds.left) / bounds.width;
	const fractionY = (y - bounds.top) / bounds.height;

	if (fractionX < 0 || fractionX > 1 || fractionY < 0 || fractionY > 1) {
		return undefined;
	}

	return { x: fractionX, y: fractionY };
}

/**
 * Reads the phone's answer to a pick.
 * @param value The parsed reply.
 * @returns The picked view, or undefined when the reply isn't one.
 */
export function pickedView(value: unknown): PickedView | undefined {
	if (typeof value !== 'object' || value === null) {
		return undefined;
	}

	const reply = value as Record<string, unknown>;
	const frame = reply.frame;
	const path = reply.path;

	if (
		!Array.isArray(frame) ||
		frame.length !== 4 ||
		!frame.every((part) => typeof part === 'number') ||
		!Array.isArray(path) ||
		!path.every((part) => typeof part === 'string')
	) {
		return undefined;
	}

	const text = (key: string) => (typeof reply[key] === 'string' ? (reply[key] as string) : null);

	return {
		identifier: text('identifier'),
		label: text('label'),
		path: path as string[],
		frame: frame as PickedView['frame'],
		kind: text('kind'),
	};
}

export type MirrorMode = 'pick' | 'control';

/**
 * Reads the text a key press types, leaving shortcuts and named keys alone.
 * @param event The key press.
 * @returns The typed text, or undefined for keys that type nothing.
 */
export function typedKey(event: {
	key: string;
	ctrlKey: boolean;
	metaKey: boolean;
	altKey: boolean;
}): string | undefined {
	if (event.ctrlKey || event.metaKey || event.altKey) {
		return undefined;
	}

	return [...event.key].length === 1 ? event.key : undefined;
}

/** Gathers quick key presses into one send, so typing on the phone keeps its order. */
export class TypingBuffer {
	private waiting = '';
	private timer: ReturnType<typeof setTimeout> | undefined;
	private sending = Promise.resolve();

	constructor(
		private readonly send: (text: string) => Promise<unknown>,
		private readonly delay = 120,
	) {}

	/**
	 * Adds text to the next send.
	 * @param text The typed text.
	 */
	add(text: string) {
		this.waiting += text;
		clearTimeout(this.timer);
		this.timer = setTimeout(() => this.flush(), this.delay);
	}

	/**
	 * Sends what is waiting now.
	 * @returns When every send so far has finished.
	 */
	flush(): Promise<void> {
		clearTimeout(this.timer);
		const text = this.waiting;
		this.waiting = '';

		if (text) {
			this.sending = this.sending
				.then(() => this.send(text))
				.then(
					() => undefined,
					() => undefined,
				);
		}

		return this.sending;
	}
}
