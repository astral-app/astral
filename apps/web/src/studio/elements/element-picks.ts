import type { ScreenNode } from '~/studio/engine/phone';

import { elementId } from './element-recorder';

/** An element around a tap that a theme rule can name. */
export type PickedElement = {
	id: string;
	/** Whether the rule takes this ID alone, rather than every ID that starts with it. */
	exact: boolean;
	kind: string;
	node: number;
};

const MAX_PICKS = 6;
const OWN_NUMBER = /^(.*[a-z][a-z._-]*[:._-])\d{5,}/i;
const LASTING = /^[a-z][a-z0-9]*(?:[._-][a-z0-9]+)*(?::[a-z0-9._-]*)?$/;
const ADDON = 'astral.';

function pathTo(tree: ScreenNode, node: number): ScreenNode[] {
	if (tree.id === node) {
		return [tree];
	}

	for (const child of tree.children) {
		const path = pathTo(child, node);

		if (path.length > 0) {
			return [tree, ...path];
		}
	}

	return [];
}

/**
 * Whether Discord keeps an ID across languages and versions, which a visible text like "Settings" isn't.
 * @param id The ID.
 * @returns True for a name written for code.
 */
export function isLasting(id: string): boolean {
	return LASTING.test(id);
}

function named(node: ScreenNode): PickedElement | undefined {
	const id = elementId(node);

	if (!id || id.startsWith(ADDON)) {
		return undefined;
	}

	const shared = OWN_NUMBER.exec(id)?.[1];

	return { id: shared ?? id, exact: !shared, kind: node.kind, node: node.id };
}

/**
 * Finds what a tap on the phone may mean: the element there and those around it.
 * @param tree The screen.
 * @param node The tapped node.
 * @returns The elements, names that last before texts, and the smallest first.
 */
export function pickedElements(tree: ScreenNode, node: number): PickedElement[] {
	const around = pathTo(tree, node)
		.toReversed()
		.flatMap((step) => named(step) ?? []);
	const once = around.filter(
		(pick, place) => around.findIndex((other) => other.id === pick.id) === place,
	);

	return [
		...once.filter((pick) => isLasting(pick.id)),
		...once.filter((pick) => !isLasting(pick.id)),
	].slice(0, MAX_PICKS);
}

/**
 * Says an element's ID in words.
 * @param id The ID, such as `composer.gift` or `message.content:`.
 * @returns The words, such as "Composer gift".
 */
export function elementName(id: string): string {
	const words = id.replace(/[:._-]+/g, ' ').trim();

	return words.charAt(0).toUpperCase() + words.slice(1);
}
