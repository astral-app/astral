import type { Happened } from './sim/timeline';
import type { Positions } from './flow/scene';
import type { Author } from '~/addons/types';

import { uiAudit, type AuditedUi, type PluginFile } from './engine/preview';
import { PhoneControl } from './phone-control';
import {
	apiEntries,
	bytecodeCost,
	enumLiterals,
	format,
	lint,
	tapMacro,
	type ApiEntry,
	type BytecodeCost,
	type EnumLiteral,
	type Problem,
	type RecordedTap,
} from './engine/tools';
import { list, type Context, type Interaction, type Report, type ToastEntry } from './sim/report';
import { deniedPaths, download, manifest, permissionsFor, permissionsMap, zip } from './export';
import { stripDocs } from './editor/sdk';
import { SAMPLE_GATEWAY, type GatewayDispatch } from './sim/gateway';
import { parseGatewayFixture } from './sim/gateway-fixture';
import { Runner } from './engine/runner';
import { examples } from './examples';
import { sharedLink } from './share';
import { assetUrl } from './assets';
import { cell } from './cell';
import { appendPluginLines, type DeviceLogEntry, type PhoneLine } from './device-log';
import { openLogStream } from './log-stream';

const LIVE_DELAY_MS = 350;
const MAX_REPEATS = 20;
const VISIBLE_TOASTS = 3;
const TOAST_MS = 5000;
// How long a closing toast stays to play its exit; matches `phone-lift` in phone-overlays.css.
const TOAST_EXIT_MS = 200;
const MOCK_API = /^\s*api = "([^"]+)",$/m;
const CORE_SYNC_MS = 400;
const ICONS = 'icons';
const FIRST_ROUTE = 'chat';
const DEVICE_BRIDGE = 'http://127.0.0.1:9325';
const PHONE_LOG_POLL_MS = 1500;
const TAP_POLL_MS = 500;

type DevicePresses = { presses?: { sequence: number; identifier: string }[]; error?: string };

export type ConsoleTab =
	| 'log'
	| 'phone'
	| 'timeline'
	| 'device'
	| 'wire'
	| 'components'
	| 'problems'
	| 'events'
	| 'timers'
	| 'calls'
	| 'tests'
	| 'debug'
	| 'report';
export type RunReason = 'run' | 'edit' | 'interaction';
export type NetworkMode = 'online' | 'slow' | 'offline';
export type PhonePlatform = 'ios' | 'android';

export type ShownToast = {
	key: string;
	entry: ToastEntry;
	generation: number;
	timeout?: ReturnType<typeof setTimeout>;
	/** Set while the toast plays its exit, before it leaves the list. */
	leaving?: boolean;
};

type Freshness = { closed?: boolean; step: number };
/** A plugin setting's value as the simulated settings screen sets it. */
type SettingValue = string | number | boolean | null;
type Settings = Record<string, SettingValue>;

/**
 * Text as a Lua long string literal, with enough `=` that the text cannot close it.
 * @param text The text.
 * @returns The literal.
 */
export function longString(text: string): string {
	let level = 0;

	while (text.includes(`]${'='.repeat(level)}]`)) level += 1;

	const equals = '='.repeat(level);

	return `[${equals}[\n${text}]${equals}]`;
}

function mainWarnings(lines: string[]): string[] {
	const blocks: string[][] = [];

	for (const line of lines) {
		if (line.startsWith('Pluto warning:')) {
			blocks.push([line]);
		} else if (blocks.length > 0) {
			blocks[blocks.length - 1].push(line);
		}
	}

	return blocks.filter((block) => block[0].includes('main.lua')).map((block) => block.join('\n'));
}

function signatures(entries: ToastEntry[]): string {
	return JSON.stringify(entries.map((entry) => [entry.title, entry.content, entry.tone]));
}

/**
 * Fetches one of the playground's files as text, such as `mock.lua` or `themes/ember.toml`.
 * @param path The file's name, as the Svelte playground fetched it.
 * @returns The text, or an empty string when it could not be fetched.
 */
export function fetchText(path: string): Promise<string> {
	return fetch(assetUrl(path), { cache: 'no-cache' })
		.then((response) => (response.ok ? response.text() : ''))
		.catch(() => '');
}

/** One plugin run: its source, the simulated phone's state and the report Pluto returned. */
export class Session {
	#source = cell('');
	#report = cell<Report | null>(null);
	#warnings = cell<string[]>([]);
	#problems = cell<Problem[]>([]);
	#accessibility: Problem[] = [];
	#audits = 0;
	#bytecode = cell<BytecodeCost | undefined>(undefined);
	#icons = cell(false);
	#locale = cell('en-US');
	#network = cell<NetworkMode>('online');
	#platform = cell<PhonePlatform>('ios');
	#denied = cell<string[]>([]);
	#menu = cell<string | null>(null);
	#sheet = cell<number | null>(null);
	#alert = cell<number | null>(null);
	#toasts = cell<ShownToast[]>([]);
	#profileTab = cell('Activity');
	#consoleTab = cell<ConsoleTab>('log');
	#ready = cell(false);
	#entries = cell(new Map<string, ApiEntry>());
	#sdkText = cell('');
	#flowPositions = cell<Positions>({});
	#authors = cell<Author[]>([]);
	#happened = cell<Happened[]>([]);
	#deviceNotice = cell<string | null>(null);
	#tapRecording = cell(false);
	#phoneLog = cell<PhoneLine[]>([]);
	#gatewayFixture = cell<{ name: string; dispatches: GatewayDispatch[] } | null>(null);
	readonly control = new PhoneControl();

	settings: Settings = {};
	private baseSettings: Settings = {};
	private interactions: Interaction[] = [];
	private generation = 0;
	private generationStarted = performance.now();
	private literals: EnumLiteral[] = [];
	private runner = new Runner();
	private coreTimer?: ReturnType<typeof setTimeout>;
	private shownToasts = new Set<string>();
	private startSignatures = '';
	private timers = new Map<string, ReturnType<typeof setTimeout>>();
	private mock = '';
	private mockApi = '';
	private sdk = '';
	private permissions = new Map<string, string>();
	private pendingRun?: ReturnType<typeof setTimeout>;
	private pendingLint?: ReturnType<typeof setTimeout>;
	private phoneLogTimer?: ReturnType<typeof setTimeout>;
	private phoneLogGeneration = 0;
	private phoneLogTransport?: WebTransport;
	private tapTimer?: ReturnType<typeof setTimeout>;
	private recordedTaps: RecordedTap[] = [];

	readonly context: Context;

	constructor() {
		const profileTab = () => this.profileTab;

		this.control.runs(() => this.addon());

		this.context = {
			push: (interaction) => this.push(interaction),
			navigate: (route) => this.navigate(route),
			openMenu: (id) => (this.menu = id),
			closeMenu: () => (this.menu = null),
			selectProfileTab: (name) => (this.profileTab = name),
			get profileTab() {
				return profileTab();
			},
		};

		this.source = examples[Object.keys(examples)[0]];
	}

	get source() {
		return this.#source.get();
	}
	set source(value: string) {
		this.#source.set(value);
	}
	get report() {
		return this.#report.get();
	}
	set report(value: Report | null) {
		this.#report.set(value);
	}
	get warnings() {
		return this.#warnings.get();
	}
	set warnings(value: string[]) {
		this.#warnings.set(value);
	}
	get problems() {
		return this.#problems.get();
	}
	get bytecode() {
		return this.#bytecode.get();
	}
	set problems(value: Problem[]) {
		this.#problems.set(value);
	}
	get platform() {
		return this.#platform.get();
	}
	set platform(value: PhonePlatform) {
		this.#platform.set(value);
	}
	get network() {
		return this.#network.get();
	}
	set network(value: NetworkMode) {
		this.#network.set(value);
		this.control.connect(value);
	}
	get denied() {
		return this.#denied.get();
	}
	set denied(value: string[]) {
		this.#denied.set(value);
	}
	get locale() {
		return this.#locale.get();
	}
	set locale(value: string) {
		this.#locale.set(value);
		this.control.speak(value);
		this.run();
	}
	get menu() {
		return this.#menu.get();
	}
	set menu(value: string | null) {
		this.#menu.set(value);
	}
	get sheet() {
		return this.#sheet.get();
	}
	set sheet(value: number | null) {
		this.#sheet.set(value);
	}
	get alert() {
		return this.#alert.get();
	}
	set alert(value: number | null) {
		this.#alert.set(value);
	}
	get toasts() {
		return this.#toasts.get();
	}
	set toasts(value: ShownToast[]) {
		this.#toasts.set(value);
	}
	get profileTab() {
		return this.#profileTab.get();
	}
	set profileTab(value: string) {
		this.#profileTab.set(value);
	}
	get gatewayFixture() {
		return this.#gatewayFixture.get();
	}

	/**
	 * Uses a recorded gateway fixture for the gateway stream instead of the built-in sample.
	 * @param name The fixture's file name.
	 * @param text The fixture's text.
	 * @returns True when the file was a recording.
	 */
	loadGatewayFixture(name: string, text: string): boolean {
		const dispatches = parseGatewayFixture(text);

		if (!dispatches) {
			this.deviceNotice = `${name} is not a gateway recording from cargo astral dev gateway record.`;

			return false;
		}

		this.#gatewayFixture.set({ name, dispatches });

		return true;
	}

	get phoneLog() {
		return this.#phoneLog.get();
	}
	get consoleTab() {
		return this.#consoleTab.get();
	}
	set consoleTab(value: ConsoleTab) {
		this.#consoleTab.set(value);
	}
	get ready() {
		return this.#ready.get();
	}
	set ready(value: boolean) {
		this.#ready.set(value);
	}
	get entries() {
		return this.#entries.get();
	}
	set entries(value: Map<string, ApiEntry>) {
		this.#entries.set(value);
	}
	get sdkText() {
		return this.#sdkText.get();
	}
	set sdkText(value: string) {
		this.#sdkText.set(value);
	}
	get flowPositions() {
		return this.#flowPositions.get();
	}
	set flowPositions(value: Positions) {
		this.#flowPositions.set(value);
	}

	/** The plugin's original authors when it was remixed from the marketplace, credited before the studio's author. */
	get authors(): Author[] {
		return this.#authors.get();
	}
	get happened() {
		return this.#happened.get();
	}
	set happened(value: Happened[]) {
		this.#happened.set(value);
	}
	get deviceNotice() {
		return this.#deviceNotice.get();
	}
	set deviceNotice(value: string | null) {
		this.#deviceNotice.set(value);
	}
	get tapRecording() {
		return this.#tapRecording.get();
	}
	async load() {
		const [mock, sdk, permissions] = await Promise.all([
			fetchText('mock.lua'),
			fetchText('astral.lua'),
			fetchText('permissions.toml'),
		]);

		this.mock = mock;
		this.mockApi = MOCK_API.exec(mock)?.[1] ?? '';
		this.sdkText = sdk;
		this.sdk = stripDocs(sdk);
		this.permissions = permissionsMap(permissions);
		this.entries = apiEntries(sdk);
		this.literals = enumLiterals(sdk);
		this.ready = true;
		void this.execute('run');
		this.restartPhone();
	}

	/** The screen the phone shows, or the icon preview. */
	get route(): string {
		return this.#icons.get() ? ICONS : (this.control.phone.frame?.route ?? FIRST_ROUTE);
	}

	/**
	 * Opens one of the phone's screens, or the icon preview.
	 * @param route The screen.
	 */
	navigate(route: string) {
		this.#icons.set(route === ICONS);

		if (route !== ICONS && this.control.phone.on && route !== this.route) {
			void this.control.phone.happen({ kind: 'open', route });
		}
	}

	harness(): string {
		const state = JSON.stringify({
			clock: Date.now(),
			locale: this.locale,
			network: this.network,
			platform: this.platform,
			denied: deniedPaths(this.permissions, this.denied),
			settings: this.baseSettings,
			interactions: this.interactions,
		});

		return `PLAYGROUND_SDK, PLAYGROUND_STATE = ${longString(this.sdk)}, ${longString(state)}\n${this.mock}`;
	}

	resetGeneration() {
		this.generation += 1;
		this.baseSettings = { ...this.settings };
		this.interactions = [];
		this.happened = [];
		this.generationStarted = performance.now();

		for (const timeout of this.timers.values()) clearTimeout(timeout);

		this.timers.clear();
		this.menu = null;
		this.sheet = null;
		this.alert = null;

		// closeToast replaces the list, so walk the one that was showing.
		const showing = this.toasts;

		for (const shown of showing) this.closeToast(shown, false);
	}

	push(interaction: Interaction) {
		if (interaction.kind === 'setting' && typeof interaction.key === 'string') {
			this.settings[interaction.key] = interaction.value as SettingValue;
		}

		this.interactions.push(interaction);
		this.happened = [
			...this.happened,
			{ interaction, at: performance.now() - this.generationStarted },
		];
		void this.execute('interaction');
	}

	/** Plays the loaded gateway recording, or a short sample, into the plugin as Discord would deliver it. */
	playGateway() {
		const generation = this.generation;

		const dispatches = this.#gatewayFixture.get()?.dispatches ?? SAMPLE_GATEWAY;

		for (const [index, { after, type, data }] of dispatches.entries()) {
			const key = `gateway:${index}`;
			const timeout = setTimeout(() => {
				this.timers.delete(key);

				if (generation === this.generation) {
					this.push({ kind: 'gateway', type, seq: index + 1, data });
				}
			}, after);

			this.timers.set(key, timeout);
		}
	}

	private scheduleTimers(report: Report) {
		const generation = this.generation;

		for (const timer of list(report.timers)) {
			const done =
				timer.cancelled ||
				(!timer.repeating && timer.fired > 0) ||
				timer.fired >= MAX_REPEATS;
			const key = `${timer.index}:${timer.fired}`;

			if (done || this.timers.has(key)) {
				continue;
			}

			const timeout = setTimeout(
				() => {
					if (generation === this.generation) {
						this.push({ kind: 'timer', index: timer.index });
					}
				},
				Math.max(16, timer.ms),
			);

			this.timers.set(key, timeout);
		}
	}

	private pickOverlays(report: Report, reason: RunReason) {
		const step = this.interactions.length;

		function fresh(entry: Freshness) {
			return !entry.closed && entry.step === step && (step > 0 || reason !== 'edit');
		}

		const sheets = list(report.sheets);
		const newestSheet = sheets.filter(fresh).at(-1);

		if (newestSheet) {
			this.sheet = newestSheet.id;
		}

		if (
			this.sheet !== null &&
			sheets.find((entry) => entry.id === this.sheet)?.closed !== false
		) {
			this.sheet = null;
		}

		const alerts = list(report.alerts);
		const newestAlert = alerts.filter(fresh).at(-1);

		if (newestAlert) {
			this.alert = newestAlert.id;
		}

		if (
			this.alert !== null &&
			alerts.find((entry) => entry.id === this.alert)?.closed !== false
		) {
			this.alert = null;
		}

		const toasts = list(report.toasts);
		const opening = toasts.filter((entry) => entry.step === 0);
		const startChanged = signatures(opening) !== this.startSignatures;

		this.startSignatures = signatures(opening);

		for (const entry of toasts) {
			const key = `${this.generation}:${entry.id}`;

			if (this.shownToasts.has(key) || entry.closed) {
				continue;
			}

			this.shownToasts.add(key);

			if (entry.step === 0 && reason === 'edit' && !startChanged) {
				continue;
			}

			this.showToast(entry, key);
		}

		for (const shown of this.toasts) {
			const current = toasts.find((entry) => entry.id === shown.entry.id);

			if (current && shown.generation === this.generation) {
				this.refreshToast(shown, current);
			}
		}
	}

	closeToast(shown: ShownToast, notify: boolean) {
		clearTimeout(shown.timeout);

		if (!this.toasts.some((candidate) => candidate.key === shown.key && !candidate.leaving)) {
			return;
		}

		this.toasts = this.toasts.map((candidate) =>
			candidate.key === shown.key ? { ...candidate, leaving: true } : candidate,
		);
		setTimeout(() => {
			this.toasts = this.toasts.filter((candidate) => candidate.key !== shown.key);
		}, TOAST_EXIT_MS);

		if (notify && shown.generation === this.generation && shown.entry.on_close) {
			this.push({ kind: 'toast_closed', toast: shown.entry.id });
		}
	}

	pressToast(shown: ShownToast, button: number) {
		this.push({ kind: 'toast_button', toast: shown.entry.id, button });
	}

	private armToast(shown: ShownToast) {
		clearTimeout(shown.timeout);

		const duration = shown.entry.duration ?? TOAST_MS;

		if (duration > 0 && typeof shown.entry.progress !== 'number') {
			shown.timeout = setTimeout(() => this.closeToast(shown, true), duration);
		}
	}

	private showToast(entry: ToastEntry, key: string) {
		const shown: ShownToast = { key, entry, generation: this.generation };

		this.toasts = [shown, ...this.toasts];
		this.armToast(shown);

		const staying = this.toasts.filter((candidate) => !candidate.leaving);

		for (const extra of staying.slice(VISIBLE_TOASTS)) {
			this.closeToast(extra, false);
		}
	}

	private refreshToast(shown: ShownToast, entry: ToastEntry) {
		if (entry.closed) {
			this.closeToast(shown, false);

			return;
		}

		if (JSON.stringify(entry) === JSON.stringify(shown.entry)) {
			return;
		}

		shown.entry = entry;
		this.toasts = [...this.toasts];
		this.armToast(shown);
	}

	relint() {
		this.problems = [
			...lint(this.source, {
				entries: this.entries,
				literals: this.literals,
				warnings: this.warnings,
				error: this.report?.error,
			}),
			...this.#accessibility,
		];
		this.#bytecode.set(bytecodeCost(this.source));
	}

	private async auditUi(report: Report) {
		const audit = ++this.#audits;
		const ui: AuditedUi[] = [
			...list(report.sheets).flatMap((sheet) =>
				sheet.spec ? [{ kind: 'sheet' as const, spec: sheet.spec }] : [],
			),
			...list(report.toasts).map((toast) => ({ kind: 'toast' as const, spec: toast })),
		];
		const found = ui.length > 0 ? await uiAudit(this.source, ui).catch(() => []) : [];

		if (audit !== this.#audits) {
			return;
		}

		this.#accessibility = found;
		this.relint();
	}

	async execute(reason: RunReason) {
		if (!this.ready) {
			return;
		}

		const result = await this.runner.run(this.harness(), this.source);

		if (!result) {
			return;
		}

		let report: Report;

		try {
			if (result.failure !== undefined) {
				throw new Error(result.failure);
			}

			report = JSON.parse(result.output ?? '') as Report;
		} catch (failure) {
			report = {
				...this.report,
				error: `The addon studio failed: ${(failure as Error).message}`,
			};
		}

		this.warnings = mainWarnings(result.warnings);
		this.report = report;
		this.relint();
		void this.auditUi(report);

		if (!report.world) {
			return;
		}

		this.pickOverlays(report, reason);
		this.scheduleTimers(report);
		this.playSounds(report, reason);
	}

	private playSounds(report: Report, reason: RunReason) {
		const step = this.interactions.length;

		if (reason === 'edit' || step === 0) {
			return;
		}

		for (const entry of list(report.sounds)) {
			if (entry.step === step && entry.sound && !entry.silenced) {
				void new Audio(`/discord-assets/sounds/${entry.sound}.mp3`)
					.play()
					.catch(() => undefined);
			}
		}
	}

	edited(source: string) {
		this.source = source;
		clearTimeout(this.pendingLint);
		this.pendingLint = setTimeout(() => this.relint(), LIVE_DELAY_MS);
		this.syncPhone();
		clearTimeout(this.pendingRun);
		this.pendingRun = setTimeout(() => {
			this.resetGeneration();
			void this.execute('edit');
		}, LIVE_DELAY_MS);
	}

	replaceSource(source: string) {
		this.source = source;
		this.resetGeneration();
		this.syncPhone();
		void this.execute('edit');
	}

	run() {
		this.resetGeneration();
		void this.execute('run');
	}

	formatted(): string {
		return format(this.source);
	}

	open(source: string, positions: Positions = {}, authors: Author[] = []) {
		this.source = source;
		this.flowPositions = positions;
		this.#authors.set(authors);
		this.settings = {};
		this.run();
		this.restartPhone();
	}

	loadExample(name: string) {
		this.open(examples[name] ?? this.source);
	}

	apiVersion(): string {
		return this.report?.api ?? this.mockApi;
	}

	permissionsOf(source: string): string[] {
		return permissionsFor(source, this.permissions);
	}

	reset() {
		this.settings = {};
		this.run();
		this.restartPhone();
	}

	private restartPhone() {
		if (this.ready) {
			void this.control.start().catch(() => undefined);
		}
	}

	async share(title: string): Promise<string> {
		const link = await sharedLink({
			title,
			source: this.source,
			positions: structuredClone(this.flowPositions),
		});

		history.replaceState(null, '', link);
		await navigator.clipboard?.writeText(link).catch(() => {});

		return link;
	}

	/**
	 * Sends the plugin to a phone through `cargo astral dev bridge`.
	 * @param name The plugin's name.
	 * @returns True when the device took it.
	 */
	async pushToDevice(name: string): Promise<boolean> {
		const built = manifest({
			name,
			api: this.apiVersion(),
			permissions: this.permissionsOf(this.source),
			authors: this.authors,
		});

		try {
			const since = await this.latestPhoneLogId().catch(() => 0);
			const response = await fetch(`${DEVICE_BRIDGE}/push`, {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ manifest: built.text, main: this.source }),
			});
			const reply = await response.text();

			this.deviceNotice = response.ok
				? `Pushed ${built.id} to the device.`
				: `The device refused the push: ${reply}`;

			if (response.ok) {
				void this.followPhoneLog(built.id, since);
			}

			return response.ok;
		} catch {
			this.deviceNotice =
				'No device bridge is running. Start one with cargo astral dev bridge, then push again.';

			return false;
		}
	}

	private async latestPhoneLogId(): Promise<number> {
		const response = await fetch(`${DEVICE_BRIDGE}/logs?since=0`);
		const entries = (await response.json()) as DeviceLogEntry[];

		return entries.at(-1)?.id ?? 0;
	}

	private async followPhoneLog(id: string, from: number) {
		const generation = ++this.phoneLogGeneration;

		clearTimeout(this.phoneLogTimer);
		this.phoneLogTransport?.close();
		this.phoneLogTransport = undefined;
		this.#phoneLog.set([]);

		let since = from;
		const poll = async () => {
			if (generation !== this.phoneLogGeneration) {
				return;
			}

			try {
				const response = await fetch(`${DEVICE_BRIDGE}/logs?since=${since}`);
				const entries = (await response.json()) as DeviceLogEntry[];

				if (Array.isArray(entries) && entries.length > 0) {
					since = entries.at(-1)?.id ?? since;
					this.#phoneLog.set(appendPluginLines(this.#phoneLog.get(), entries, id));
				}
			} catch {
				return;
			}

			this.phoneLogTimer = setTimeout(() => void poll(), PHONE_LOG_POLL_MS);
		};

		const transport = await openLogStream(DEVICE_BRIDGE, from, (entries) => {
			if (generation === this.phoneLogGeneration && entries.length > 0) {
				this.#phoneLog.set(appendPluginLines(this.#phoneLog.get(), entries, id));
			}
		});

		if (generation !== this.phoneLogGeneration) {
			transport?.close();

			return;
		}

		if (transport) {
			this.phoneLogTransport = transport;

			return;
		}

		await poll();
	}

	private async presses(after: number): Promise<DevicePresses> {
		const response = await fetch(`${DEVICE_BRIDGE}/presses?after=${after}`);

		return (await response.json()) as DevicePresses;
	}

	async startTapRecording(): Promise<boolean> {
		let after: number;

		try {
			const reply = await this.presses(0);

			if (!reply.presses) {
				this.deviceNotice = `The phone could not list its presses: ${reply.error ?? 'no reply'}`;

				return false;
			}

			after = reply.presses.at(-1)?.sequence ?? 0;
		} catch {
			this.deviceNotice = 'Pair a phone and start the device bridge to record taps.';

			return false;
		}

		this.recordedTaps = [];
		this.#tapRecording.set(true);
		this.deviceNotice = 'Recording taps on the phone. Run the command again to stop.';
		let previous = performance.now();

		const poll = async () => {
			if (!this.#tapRecording.get()) {
				return;
			}

			try {
				for (const press of (await this.presses(after)).presses ?? []) {
					const now = performance.now();
					after = press.sequence;
					this.recordedTaps.push({
						identifier: press.identifier,
						seconds_before: (now - previous) / 1000,
					});
					previous = now;
				}
			} catch {
				this.stopTapRecording();
				this.deviceNotice = 'Lost the phone while recording taps.';

				return;
			}

			this.tapTimer = setTimeout(() => void poll(), TAP_POLL_MS);
		};

		this.tapTimer = setTimeout(() => void poll(), TAP_POLL_MS);

		return true;
	}

	stopTapRecording(): string | undefined {
		clearTimeout(this.tapTimer);
		this.#tapRecording.set(false);

		if (this.recordedTaps.length === 0) {
			this.deviceNotice = 'No taps on controls astral names were recorded.';

			return undefined;
		}

		const lua = tapMacro(this.recordedTaps);
		this.deviceNotice = `Recorded ${this.recordedTaps.length} taps.`;
		this.recordedTaps = [];

		return lua;
	}

	async captureDeviceScreen(name: string): Promise<boolean> {
		try {
			const response = await fetch(`${DEVICE_BRIDGE}/screenshot`);
			const reply = (await response.json()) as { png_base64?: string; error?: string };

			if (!response.ok || !reply.png_base64) {
				this.deviceNotice = `The phone could not capture its screen: ${reply.error ?? response.statusText}`;

				return false;
			}

			const bytes = Uint8Array.from(atob(reply.png_base64), (character) =>
				character.charCodeAt(0),
			);
			const link = document.createElement('a');
			const stamp = new Date().toISOString().replace(/[:.]/g, '-');

			link.href = URL.createObjectURL(new Blob([bytes], { type: 'image/png' }));
			link.download = `${name || 'screen'}-${stamp}.png`;
			link.click();
			URL.revokeObjectURL(link.href);
			this.deviceNotice = `Saved ${link.download}.`;

			return true;
		} catch {
			this.deviceNotice =
				'No device bridge is running. Start one with cargo astral dev bridge, then capture again.';

			return false;
		}
	}

	/**
	 * The plugin as the files core loads.
	 * @param name The plugin's name.
	 * @returns Its manifest and main file.
	 */
	pluginFiles(name = 'Addon studio'): PluginFile[] {
		const built = manifest({
			name,
			api: this.apiVersion(),
			permissions: this.permissionsOf(this.source),
			authors: this.authors,
		});

		return [
			{ name: `${built.id}/manifest.toml`, text: built.text },
			{ name: `${built.id}/main.lua`, text: this.source },
		];
	}

	/**
	 * The plugin as a folder for a repository, under the ID it will be published as.
	 * @param name The plugin's name.
	 * @param id The plugin ID.
	 * @returns The manifest and main file, by their names in the folder.
	 */
	publishFiles(name: string, id: string, description?: string): PluginFile[] {
		const built = manifest({
			name,
			id,
			description,
			api: this.apiVersion(),
			permissions: this.permissionsOf(this.source),
			authors: this.authors,
		});

		return [
			{ name: 'manifest.toml', text: built.text },
			{ name: 'main.lua', text: this.source },
		];
	}

	/** The plugin as the phone loads it, without the permissions the studio denies. */
	private addon() {
		const permissions = this.permissionsOf(this.source).filter(
			(permission) => !this.denied.includes(permission),
		);
		const built = manifest({
			name: 'Addon studio',
			api: this.apiVersion(),
			permissions,
			authors: this.authors,
		});

		return {
			id: built.id,
			manifest: built.text,
			main: this.source,
			files: [
				{ name: `${built.id}/manifest.toml`, text: built.text },
				{ name: `${built.id}/main.lua`, text: this.source },
			],
		};
	}

	private syncPhone() {
		clearTimeout(this.coreTimer);
		this.coreTimer = setTimeout(() => void this.control.reload(), CORE_SYNC_MS);
	}

	exportPlugin(name: string) {
		const built = manifest({
			name,
			api: this.apiVersion(),
			permissions: this.permissionsOf(this.source),
			authors: this.authors,
		});

		download(
			zip([
				{ name: `${built.id}/manifest.toml`, text: built.text },
				{ name: `${built.id}/main.lua`, text: this.source },
			]),
			`${built.id}.zip`,
		);
	}
}
