import type { JsonObject, JsonValue } from '~/json';

export type Seen = { identifier: string; text: string };

export type TextChange = { identifier: string; phone: string; simulated: string };

export type ScreenComparison = {
	onlyOnPhone: Seen[];
	onlyInSimulator: Seen[];
	changedText: TextChange[];
	textOnlyOnPhone: string[];
	textOnlyInSimulator: string[];
};

const MAX_LISTED = 40;

function isNode(value: JsonValue | undefined): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function field(node: JsonObject, own: string, prop: string): string {
	const direct = node[own];
	const props = isNode(node.props) ? node.props[prop] : undefined;
	const value = typeof direct === 'string' ? direct : props;

	return typeof value === 'string' ? value : '';
}

function spansText(node: JsonObject): string {
	const spans = isNode(node.props) && Array.isArray(node.props.spans) ? node.props.spans : [];

	return spans
		.map((span) => (isNode(span) && typeof span.text === 'string' ? span.text : ''))
		.join('');
}

function seenOf(node: JsonObject): Seen {
	const text =
		field(node, 'text', 'text') ||
		spansText(node) ||
		field(node, 'label', 'accessibilityLabel');

	return { identifier: field(node, 'identifier', 'accessibilityId'), text: text.trim() };
}

function collect(tree: JsonValue, into: Seen[] = []): Seen[] {
	if (!isNode(tree)) {
		return into;
	}

	const seen = seenOf(tree);

	if (seen.identifier || seen.text) {
		into.push(seen);
	}

	for (const child of Array.isArray(tree.children) ? tree.children : []) {
		collect(child, into);
	}

	return into;
}

function byIdentifier(seen: Seen[]): Map<string, Seen> {
	return new Map(
		seen.filter((entry) => entry.identifier).map((entry) => [entry.identifier, entry]),
	);
}

function texts(seen: Seen[]): Set<string> {
	return new Set(
		seen.filter((entry) => !entry.identifier && entry.text).map((entry) => entry.text),
	);
}

/**
 * What differs between the real phone's screen and the simulated one, by accessibility id and shown text.
 * @param phone The real phone's view tree, as its `/tree` route answers.
 * @param simulated The simulated phone's screen tree.
 * @returns The ids and texts only one side shows, and ids whose text differs.
 */
export function compareScreens(phone: JsonValue, simulated: JsonValue): ScreenComparison {
	const phoneSeen = collect(phone);
	const simulatedSeen = collect(simulated);
	const phoneIds = byIdentifier(phoneSeen);
	const simulatedIds = byIdentifier(simulatedSeen);
	const phoneTexts = texts(phoneSeen);
	const simulatedTexts = texts(simulatedSeen);

	return {
		onlyOnPhone: [...phoneIds.values()]
			.filter((entry) => !simulatedIds.has(entry.identifier))
			.slice(0, MAX_LISTED),
		onlyInSimulator: [...simulatedIds.values()]
			.filter((entry) => !phoneIds.has(entry.identifier))
			.slice(0, MAX_LISTED),
		changedText: [...phoneIds.values()]
			.flatMap((entry) => {
				const other = simulatedIds.get(entry.identifier);

				return other && other.text !== entry.text
					? [{ identifier: entry.identifier, phone: entry.text, simulated: other.text }]
					: [];
			})
			.slice(0, MAX_LISTED),
		textOnlyOnPhone: [...phoneTexts]
			.filter((text) => !simulatedTexts.has(text))
			.slice(0, MAX_LISTED),
		textOnlyInSimulator: [...simulatedTexts]
			.filter((text) => !phoneTexts.has(text))
			.slice(0, MAX_LISTED),
	};
}

/**
 * How many differences a comparison found.
 * @param comparison The comparison.
 * @returns The count, zero when the screens match.
 */
export function differenceCount(comparison: ScreenComparison): number {
	return (
		comparison.onlyOnPhone.length +
		comparison.onlyInSimulator.length +
		comparison.changedText.length +
		comparison.textOnlyOnPhone.length +
		comparison.textOnlyInSimulator.length
	);
}
