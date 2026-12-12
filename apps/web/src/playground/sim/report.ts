import type { JsonObject } from '~/server/sync';

export type Color = string | number;

export type User = {
	id: string;
	username?: string;
	global_name?: string;
	bot?: boolean;
};

export type Message = {
	id: string;
	content?: string;
	author: User;
	timestamp?: string;
	mentions?: User[];
	ephemeral?: boolean;
};

export type Channel = { id: string; name: string };

export type World = {
	me: string;
	channel: Channel;
	users?: Record<string, User>;
	messages?: Message[];
};

export type DecorationSpec = {
	text?: string;
	icon?: string;
	shape?: string;
	color?: Color;
	colors?: Color[];
	text_color?: Color;
	tint?: Color;
	sheen?: boolean;
	trailing?: boolean;
};

export type TextRun = {
	text?: string;
	color?: Color;
	bold?: boolean;
	italic?: boolean;
	underline?: boolean;
};

export type InsertSpec = {
	type?: string;
	kind?: string;
	children?: InsertSpec[];
	text?: string;
	runs?: TextRun[];
	icon?: string;
	uri?: string;
	label?: string;
	cover?: boolean;
	muted?: boolean;
	props?: JsonObject;
	action?: string;
	value?: number;
	steps?: number;
	color?: Color;
	size?: number;
	bold?: boolean;
	weight?: number;
	font?: string;
	max_lines?: number;
	row?: boolean;
	justify?: string;
	align?: string;
	padding?: number | number[];
	margin?: number | number[];
	background?: Color;
	radius?: number | 'surface';
	width?: number;
	height?: number;
	fill?: boolean;
	fixed?: boolean;
	grow?: boolean;
	pulse?: number;
	pulse_delay?: number;
	group?: string;
	group_style?: InsertSpec;
	group_frame?: InsertSpec;
};

export type Insert = {
	index: number;
	placement: string;
	message?: string;
	selector?: string;
	nodes?: InsertSpec[];
};

export type SettingOption = { value: string; title?: string };

export type SettingRow = {
	key: string;
	/** `switch`, `choice`, `number`, `text`, `color`, `button`, `notice` or a newer kind. */
	kind: string;
	title?: string;
	subtitle?: string;
	detail?: string;
	value?: unknown;
	options?: SettingOption[];
	min?: number;
	max?: number;
	step?: number;
};

export type SettingSection = { title?: string; rows?: SettingRow[] };

export type Action = {
	index: number;
	label: string;
	icon?: string;
	place?: string;
	danger?: boolean;
	labels?: Record<string, string>;
	hidden?: Record<string, boolean>;
};

export type ComposerButton = {
	index: number;
	label: string;
	icon?: string;
	color?: Color;
	visible?: boolean;
};

export type SheetButton = {
	label?: string;
	title?: string;
	content?: string;
	style?: string;
	action?: string;
	value?: unknown;
};

export type SheetItem = {
	type?: string;
	text?: string;
	color?: string;
	align?: string;
	message?: Partial<Message>;
	author?: User;
	content?: string;
	size?: number;
	url?: string;
	uri?: string;
	label?: string;
	height?: number;
	icon?: string;
	name?: string;
	filename?: string;
	source?: string;
	placeholder?: string;
	value?: string;
	multiline?: boolean;
	action?: string;
	style?: string;
	title?: string;
	buttons?: SheetButton[];
	direction?: string;
	items?: SheetItem[];
	children?: SheetItem[];
};

export type SheetSpec = {
	title?: string;
	expanded?: boolean;
	compact?: boolean;
	grabber?: boolean;
	dismissable?: boolean;
	header?: SheetItem[];
	items?: SheetItem[];
	footer?: SheetItem[];
};

export type Overlay = { id: number; step: number; closed?: boolean };

export type SheetEntry = Overlay & { spec?: SheetSpec };

export type AlertEntry = Overlay & {
	title?: string;
	message?: string;
	buttons?: string[];
	danger?: boolean;
};

export type ToastButton = { content?: string; variant?: string };

export type ToastEntry = Overlay & {
	title?: string;
	content?: string;
	/** `success`, `info`, `warning`, `error` or a newer tone. */
	tone?: string;
	buttons?: ToastButton[];
	progress?: number;
	duration?: number;
	on_close?: boolean;
};

export type Timer = {
	index: number;
	ms: number;
	repeating?: boolean;
	fired: number;
	cancelled?: boolean;
};

export type EventEntry = { index: number; event: string; active?: boolean };

export type GatewayEntry = { step: number; type: string; outcome: 'kept' | 'dropped' | 'replaced' };

export type Call = { call: string; args?: unknown[]; step?: number };

export type ProfileTab = { index: number; label: string; nodes?: InsertSpec[] };

export type Background = { color?: Color; radius?: number; bubble?: boolean };

export type SoundEntry = {
	step: number;
	sound?: string;
	silenced?: boolean;
	file?: string;
	volume?: number;
	stop?: boolean;
	speech?: string;
};

export type StepCost = { step: number; instructions: number; ms: number };

export type Report = {
	api?: string;
	costs?: StepCost[];
	error?: string;
	world?: World;
	logs?: string[];
	log_steps?: number[];
	clipboard?: string | null;
	events?: EventEntry[];
	timers?: Timer[];
	calls?: Call[];
	gateway?: GatewayEntry[];
	sounds?: SoundEntry[];
	sheets?: SheetEntry[];
	alerts?: AlertEntry[];
	toasts?: ToastEntry[];
	settings?: SettingSection[];
	actions?: Action[];
	menu_actions?: Action[];
	composer_buttons?: ComposerButton[];
	composer_text?: string;
	commands?: { name: string; description?: string }[];
	inserts?: Insert[];
	relabels?: Record<string, string>;
	decorations?: Record<string, DecorationSpec[]>;
	backgrounds?: Record<string, Background>;
	profile_tabs?: ProfileTab[];
};

// Each interaction kind carries its own fields (an index, a key, a value), read by the mock harness.
// oxlint-disable-next-line oxc-config/no-unsafe-dictionary-type
export type Interaction = { kind: string; [field: string]: unknown };

export type Context = {
	push(interaction: Interaction): void;
	navigate(route: string): void;
	openMenu(messageId: string): void;
	closeMenu(): void;
	selectProfileTab(name: string): void;
	readonly profileTab: string;
};

/**
 * A report list, or an empty one when Lua sent nothing (an empty Lua table encodes as an object).
 * @param value The list.
 * @returns An array.
 */
export function list<T>(value: T[] | undefined | null): T[] {
	return Array.isArray(value) ? value : [];
}

/**
 * A report colour as CSS.
 * @param color A CSS string, an ARGB number or a token name.
 * @param fallback Used when there is no colour.
 * @returns The CSS colour.
 */
export function css(color: Color | undefined | null, fallback = ''): string {
	if (color === undefined || color === null || color === '') {
		return fallback;
	}

	if (color === 'text') {
		return 'var(--text)';
	}

	if (color === 'surface') {
		return 'var(--composer)';
	}

	if (typeof color === 'number') {
		const argb = color >>> 0;
		const alpha = ((argb >>> 24) & 255) / 255;

		return `rgba(${(argb >>> 16) & 255}, ${(argb >>> 8) & 255}, ${argb & 255}, ${alpha.toFixed(3)})`;
	}

	return color;
}

/**
 * Padding or margin as CSS, from one number or `[left, top, right, bottom]`.
 * @param value The value.
 * @returns The CSS shorthand.
 */
export function quad(value: number | number[] | undefined): string | undefined {
	if (typeof value === 'number') {
		return `${value}px`;
	}

	if (!Array.isArray(value)) {
		return undefined;
	}

	const [left = 0, top = 0, right = 0, bottom = 0] = value;

	return `${top}px ${right}px ${bottom}px ${left}px`;
}

/**
 * A user's display name.
 * @param user The user.
 * @returns The name.
 */
export function nameOf(user: User | undefined): string {
	return user?.global_name ?? user?.username ?? '';
}

/**
 * The letter an avatar shows.
 * @param name The name.
 * @returns One capital letter.
 */
export function initials(name: string | undefined): string {
	return (name || '?').trim().slice(0, 1).toUpperCase();
}

/**
 * A stable hue for a user's avatar.
 * @param id The user ID.
 * @returns The hue in degrees.
 */
export function hue(id: string): number {
	let total = 0;

	for (const character of id) total = (total * 31 + character.charCodeAt(0)) % 360;

	return total;
}

/**
 * A label a plugin renamed, or the default.
 * @param report The run's report.
 * @param key The label key.
 * @param fallback The default label.
 * @returns The label.
 */
export function relabel(report: Report, key: string, fallback: string): string {
	return report.relabels?.[key] ?? fallback;
}

/**
 * The decorations a plugin added to one target.
 * @param report The run's report.
 * @param key The target key.
 * @returns The decorations.
 */
export function decorations(report: Report, key: string): DecorationSpec[] {
	return list(report.decorations?.[key]);
}

/**
 * The inserts at one placement, optionally for one message.
 * @param report The run's report.
 * @param placement The placement.
 * @param message A message ID to narrow to.
 * @returns The inserts.
 */
export function insertsAt(report: Report, placement: string, message?: string): Insert[] {
	return list(report.inserts).filter(
		(entry) =>
			entry.placement === placement && (message === undefined || entry.message === message),
	);
}
