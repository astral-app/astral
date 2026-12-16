import type { PhoenixNode } from '~/playground/engine/preview';

export type Motion = 'push' | 'sheet';
export type PressKind = 'tap' | 'long';
export type Destination = { route: string; motion: Motion | null };
export type Navigator = { previousRoute: string | undefined; back: () => boolean };

type Link = { id: RegExp; kind: PressKind; route: string; motion: Motion | null };

/** Where a press that goes back leads. */
export const BACK = 'back';

const HOMES = new Set(['home', 'servers', 'dms']);
const UNCOVERED = new Set([
	'chat',
	'search',
	'notifications',
	'settings',
	'you',
	'members',
	'menu',
	'profile',
	'emoji',
]);
const EXPRESSIONS = 'composer.expressions';
const PRESS_EVENTS = new Set(['press', 'longPress']);

const LINKS: Link[] = [
	{ id: /^nav\.back$|^Back$/, kind: 'tap', route: BACK, motion: 'push' },
	{ id: /^message\.actions\./, kind: 'tap', route: BACK, motion: 'sheet' },
	{ id: /^navigation\.messages$/, kind: 'tap', route: 'dms', motion: null },
	{ id: /^navigation\.server:/, kind: 'tap', route: 'home', motion: null },
	{ id: /^navigation\.channel:|^dm\.row:/, kind: 'tap', route: 'chat', motion: 'push' },
	{ id: /^you_bar_profile_button$/, kind: 'tap', route: 'you', motion: 'sheet' },
	{ id: /^you_bar_notifications_button$/, kind: 'tap', route: 'notifications', motion: 'push' },
	{ id: /^you_tab_settings_button$/, kind: 'tap', route: 'settings', motion: 'sheet' },
	{ id: /^(guild|dm)-search$|^search\.entry$/, kind: 'tap', route: 'search', motion: 'push' },
	{ id: /^dm\.header$/, kind: 'tap', route: 'members', motion: 'sheet' },
	{ id: /^message\.(avatar|author):/, kind: 'tap', route: 'profile', motion: 'sheet' },
	{ id: /^composer\.expressions$/, kind: 'tap', route: 'emoji', motion: 'sheet' },
	{ id: /^message-row$/, kind: 'long', route: 'menu', motion: 'sheet' },
];

function textProp(node: PhoenixNode, key: string): string {
	const value = node.props[key];

	return typeof value === 'string' ? value : '';
}

function listens(node: PhoenixNode): boolean {
	const { on } = node.props;

	return Array.isArray(on) && on.some((event) => PRESS_EVENTS.has(String(event)));
}

function isNamed(node: PhoenixNode): boolean {
	return Boolean(textProp(node, 'accessibilityId') || textProp(node, 'accessibilityLabel'));
}

/**
 * Says whether pressing a node does something in Discord, so a press stops there.
 * Unnamed parts of a control, like the avatar in the profile bar, leave it to what they sit on.
 * @param node The node under the finger.
 * @param kind A tap or a long press.
 * @returns Whether the node takes the press.
 */
export function takesPress(node: PhoenixNode, kind: PressKind): boolean {
	return (
		destinationOf(node, kind) !== undefined ||
		node.kind === 'input' ||
		(listens(node) && isNamed(node)) ||
		(kind === 'long' && node.props.rowActions === true)
	);
}

/**
 * Finds the screen a press on one of Discord's nodes leads to, by the ids Discord gives its controls.
 * @param node The pressed node.
 * @param kind A tap or a long press.
 * @returns The route and its transition, or undefined when the press stays on the screen.
 */
export function destinationOf(node: PhoenixNode, kind: PressKind): Destination | undefined {
	const names = [textProp(node, 'accessibilityId')];

	if (
		kind === 'tap' &&
		names.includes(EXPRESSIONS) &&
		node.props.accessibilityExpanded === true
	) {
		return { route: BACK, motion: 'sheet' };
	}

	if (listens(node)) {
		names.push(textProp(node, 'accessibilityLabel'));
	}

	const link = LINKS.find(
		(candidate) => candidate.kind === kind && names.some((name) => candidate.id.test(name)),
	);

	return link && { route: link.route, motion: link.motion };
}

/**
 * Finds the screen going back leads to. A chat always returns to a list, as Discord's does.
 * @param route The screen on show.
 * @param navigator The routes shown before it.
 * @returns The route to open, or undefined when the previous one should be restored.
 */
export function routeBehind(route: string, navigator: Navigator): string | undefined {
	const previous = navigator.previousRoute;

	if (route === 'chat') {
		return previous && HOMES.has(previous) ? undefined : 'home';
	}

	return previous === undefined ? 'home' : undefined;
}

/**
 * Finds the screen a finger uncovers, dragging a screen right or a sheet down. Lists have none, as in Discord.
 * @param route The screen on show.
 * @param navigator The routes shown before it.
 * @returns The route under it, or undefined when it cannot be dragged away.
 */
export function routeUnder(route: string, navigator: Navigator): string | undefined {
	return UNCOVERED.has(route)
		? (routeBehind(route, navigator) ?? navigator.previousRoute)
		: undefined;
}
