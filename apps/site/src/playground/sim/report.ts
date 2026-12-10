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

export type TextRun = { text?: string; color?: Color; bold?: boolean; italic?: boolean; underline?: boolean };

export type InsertSpec = {
	type?: string;
	kind?: string;
	children?: InsertSpec[];
	text?: string;
	runs?: TextRun[];
	icon?: string;
	uri?: string;
	muted?: boolean;
	props?: Record<string, unknown>;
	label?: string;
	cover?: boolean;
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
	radius?: number | "surface";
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
	kind: "switch" | "choice" | "number" | "text" | "color" | "button" | "notice" | string;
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

export type ComposerButton = { index: number; label: string; icon?: string; color?: Color; visible?: boolean };

export type SheetButton = { label?: string; title?: string; content?: string; style?: string; action?: string; value?: unknown };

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

export type AlertEntry = Overlay & { title?: string; message?: string; buttons?: string[]; danger?: boolean };

export type ToastButton = { content?: string; variant?: string };

export type ToastEntry = Overlay & {
	title?: string;
	content?: string;
	tone?: "success" | "info" | "warning" | "error" | string;
	buttons?: ToastButton[];
	progress?: number;
	duration?: number;
	on_close?: boolean;
};

export type Timer = { index: number; ms: number; repeating?: boolean; fired: number; cancelled?: boolean };

export type EventEntry = { index: number; event: string; active?: boolean };

export type GatewayEntry = { step: number; type: string; outcome: "kept" | "dropped" | "replaced" };

export type Call = { call: string; args?: unknown[]; step?: number };

export type ProfileTab = { index: number; label: string; nodes?: InsertSpec[] };

export type Background = { color?: Color; radius?: number; bubble?: boolean };

export type Report = {
	api?: string;
	error?: string;
	world?: World;
	logs?: string[];
	log_steps?: number[];
	clipboard?: string | null;
	events?: EventEntry[];
	gateway?: GatewayEntry[];
	timers?: Timer[];
	calls?: Call[];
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

export type Interaction = { kind: string; [field: string]: unknown };

export type Context = {
	push(interaction: Interaction): void;
	navigate(route: string): void;
	openMenu(messageId: string): void;
	closeMenu(): void;
	selectProfileTab(name: string): void;
	readonly profileTab: string;
};

export function list<T>(value: T[] | undefined | null): T[] {
	return Array.isArray(value) ? value : [];
}

export function css(color: Color | undefined | null, fallback = ""): string {
	if (color === undefined || color === null || color === "") return fallback;
	if (color === "text") return "var(--text)";
	if (color === "surface") return "var(--composer)";
	if (typeof color === "number") {
		const argb = color >>> 0;
		const alpha = ((argb >>> 24) & 255) / 255;
		return `rgba(${(argb >>> 16) & 255}, ${(argb >>> 8) & 255}, ${argb & 255}, ${alpha.toFixed(3)})`;
	}
	return color;
}

export function quad(value: number | number[] | undefined): string | undefined {
	if (typeof value === "number") return `${value}px`;
	if (!Array.isArray(value)) return undefined;
	const [left = 0, top = 0, right = 0, bottom = 0] = value;
	return `${top}px ${right}px ${bottom}px ${left}px`;
}

export function nameOf(user: User | undefined): string {
	return user?.global_name ?? user?.username ?? "";
}

export function initials(name: string | undefined): string {
	return (name || "?").trim().slice(0, 1).toUpperCase();
}

export function hue(id: string): number {
	let total = 0;
	for (const character of id) total = (total * 31 + character.charCodeAt(0)) % 360;
	return total;
}

export function relabel(report: Report, key: string, fallback: string): string {
	return report.relabels?.[key] ?? fallback;
}

export function decorations(report: Report, key: string): DecorationSpec[] {
	return list(report.decorations?.[key]);
}

export function insertsAt(report: Report, placement: string, message?: string): Insert[] {
	return list(report.inserts).filter((entry) => entry.placement === placement && (message === undefined || entry.message === message));
}
