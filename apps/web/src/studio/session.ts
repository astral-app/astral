import type { StudioPlace } from './word-trail';
import type { AddonFile } from './workspace/addon-files';
import { mediaKey, pushedMedia } from './workspace/plugin-media';
import { MAIN_FILE, pluginCode, shippedFiles, type PluginFiles } from './workspace/plugin-files';
import type { JsonValue } from '~/json';
import type { Positions } from './flow/scene';
import { fits, type ScreenShape } from './phone-size';
import type { Author } from '~/addons/types';
import type { NetworkName } from './engine/network-profiles';

import { openedUi, stageCosts, type ActivityEntry } from './activity';
import { uiAudit } from './engine/preview';
import { pickedView, type PickedView } from './mirror-pick';
import { PhoneControl } from './phone-control';
import {
	apiEntries,
	apiVersion,
	apiVersions,
	costHints,
	enumLiterals,
	format,
	neededApi,
	tapMacro,
	type ApiEntry,
	type EnumLiteral,
	type Problem,
	type RecordedTap,
} from './engine/tools';
import { checkFile } from './engine/checker';
import type { BytecodeCost } from './engine/checking';
import { deviceId, download, manifest, slug, zip } from './export';
import { phoneDetails, type PluginDetails } from './workspace/plugin-details';
import { permissionsFor, permissionsMap } from './permissions';
import type { GatewayDispatch } from './sim/gateway';
import { parseGatewayFixture } from './sim/gateway-fixture';
import { realSession, type RecordedPress, type RealSession } from './real-session';
import { FlowWay } from './flow/way';
import { Pins } from './debugging/pins';
import { EditHistory, samePlugin, type EditState, type Undoable } from './edit-history';
import { examples } from './examples';
import { assetUrl } from './assets';
import { cell } from './cell';
import { appendPluginLines, type DeviceLogEntry, type PhoneLine } from './device-log';
import { DevStream } from './dev-stream';
import { openLogStream } from './log-stream';
import { PhoneChannel } from './phone-channel';
import type { UsbPhone } from './usb/usb-phone';
import { hostCoEdit, joinCoEdit } from './co-edit/peer';
import { SharedFiles } from './co-edit/shared-files';
import { offerFiles, startCoEdit, takeFiles, type CoEditing } from './co-edit/sync';
import type { Wire } from './co-edit/wire';
import { MIRROR_LABEL, PhoneMirror } from './phone-mirror';

const LIVE_DELAY_MS = 350;
const CORE_SYNC_MS = 400;
const ICONS = 'icons';
const FIRST_ROUTE = 'chat';
const DEVICE_BRIDGE = 'http://127.0.0.1:9325';
const HOT_RELOAD_PAUSE_MS = 400;

/** Opens a plugin another studio shares and tells the name of its storage, or nothing when it could not. */
export type OpenShared = (
	files: PluginFiles,
	name: string | undefined,
	media: AddonFile[],
) => Promise<string | undefined>;

type PushOutcome = { ok: boolean; text: string };
const PHONE_LOG_POLL_MS = 1500;
const TAP_POLL_MS = 500;

type DevicePresses = { presses?: { sequence: number; identifier: string }[]; error?: string };

export type ConsoleTab =
	| 'log'
	| 'phone'
	| 'timeline'
	| 'history'
	| 'recording'
	| 'motion'
	| 'discord'
	| 'wire'
	| 'components'
	| 'elements'
	| 'problems'
	| 'events'
	| 'timers'
	| 'pins'
	| 'calls'
	| 'bridge'
	| 'traffic'
	| 'notebook'
	| 'pair'
	| 'ask'
	| 'tests'
	| 'ready'
	| 'debug'
	| 'profile'
	| 'lesson';
export type NetworkMode = NetworkName;
export type PhonePlatform = 'ios' | 'android';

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

/**
 * Fetches one of the studio's files as text, such as `astral.lua` or `themes/ember.toml`.
 * @param path The file's name, as the studio fetched it.
 * @returns The text, or an empty string when it could not be fetched.
 */
export function fetchText(path: string): Promise<string> {
	return fetch(assetUrl(path), { cache: 'no-cache' })
		.then((response) => (response.ok ? response.text() : ''))
		.catch(() => '');
}

/** The plugin being written: its source, what the linter finds in it, and the phone that runs it. */
export class Session {
	#source = cell('');
	#coEditing = cell<CoEditing | undefined>(undefined);
	#warnings = cell<string[]>([]);
	#problems = cell<Problem[]>([]);
	#accessibility: Problem[] = [];
	#costs: Problem[] = [];
	#bugs: Problem[] = [];
	#audits = 0;
	#bytecode = cell<BytecodeCost | undefined>(undefined);
	#icons = cell(false);
	#locale = cell('en-US');
	#network = cell<NetworkMode>('online');
	#fromLink = cell(false);
	#platform = cell<PhonePlatform>('ios');
	#shape = cell<ScreenShape>('portrait');
	#denied = cell<string[]>([]);
	#olderApi = cell('');
	#consoleTab = cell<ConsoleTab>('log');
	#place = cell<StudioPlace | null>(null);
	#ready = cell(false);
	#phoneShown = false;
	#entries = cell(new Map<string, ApiEntry>());
	#sdkText = cell('');
	#flowPositions = cell<Positions>({});
	#files = cell<PluginFiles>({});
	#media = cell<AddonFile[]>([]);
	#openPath = cell(MAIN_FILE);
	/** Answers whoever is signed in, as an addon's author. */
	signedIn: () => Author | undefined = () => undefined;
	#authors = cell<Author[]>([]);
	#details = cell<PluginDetails>({});
	#plugin = 'draft';
	#shared: SharedFiles | undefined;
	#departures = 0;
	#deviceNotice = cell<string | null>(null);
	#tapRecording = cell(false);
	#sessionRecording = cell(false);
	#realSession = cell<RealSession | null>(null);
	#hotReload = cell<string | undefined>(undefined);
	#phoneLog = cell<PhoneLine[]>([]);
	#phoneChannel = cell<PhoneChannel | undefined>(undefined);
	#usbPhone = cell<UsbPhone | undefined>(undefined);
	#gatewayFixture = cell<{ name: string; dispatches: GatewayDispatch[] } | null>(null);
	readonly control = new PhoneControl();
	/** The way something that happened took through the flow. */
	readonly flowWay = new FlowWay((moment) => this.control.wayOf(moment));
	/** The real call that is made again after every edit. */
	readonly pins = new Pins({
		wait: (target) => this.control.waitForCall(target, this.textOf(target.path)),
		caught: () => this.control.caughtCall(),
		forget: () => this.control.forgetCall(),
		make: (pin) => this.control.makeCall(pin),
		test: (pin) => this.control.testOfCall(pin),
	});
	/** The changes made to the open plugin, to step through. */
	readonly steps: Undoable = {
		edits: () => this.edits,
		undo: () => this.undo(),
		redo: () => this.redo(),
		travel: (steps) => this.travel(steps),
	};
	readonly edits = new EditHistory(() => this.editState(), { same: samePlugin });

	private literals: EnumLiteral[] = [];
	private knownPaths: [string, string][] = [];
	#checks = 0;
	/** Settles once the last change was checked. */
	checked: Promise<void> = Promise.resolve();
	private coreTimer?: ReturnType<typeof setTimeout>;
	private permissions = new Map<string, string>();
	private pendingLint?: ReturnType<typeof setTimeout>;
	private phoneLogTimer?: ReturnType<typeof setTimeout>;
	private phoneLogGeneration = 0;
	private phoneLogTransport?: WebTransport;
	private devStream?: DevStream;
	private hotReloadTimer?: ReturnType<typeof setTimeout>;
	private tapTimer?: ReturnType<typeof setTimeout>;
	private recordedTaps: RecordedTap[] = [];
	private sessionTimer?: ReturnType<typeof setTimeout>;
	private sessionPresses: RecordedPress[] = [];

	constructor() {
		this.control.runs(() => this.addon());
		this.control.onProblem(() => this.relint());
		this.control.onActivity((entries) => {
			this.measureCosts();
			void this.auditUi(entries);
		});
		this.source = examples[Object.keys(examples)[0]];
	}

	get source() {
		return this.#source.get();
	}
	set source(value: string) {
		this.#source.set(value);
		this.changedHere();
	}

	/** The plugin's files beside its main.lua. */
	get files(): PluginFiles {
		return this.#files.get();
	}
	set files(value: PluginFiles) {
		this.#files.set(value);
		this.leaveLostFile();
		this.changedHere();
	}

	/** The plugin's pictures and sounds. */
	get media(): AddonFile[] {
		return this.#media.get();
	}
	private set media(value: AddonFile[]) {
		this.#media.set(value);
		this.leaveLostFile();
		this.changedHere();
	}

	private has(path: string): boolean {
		return (
			path === MAIN_FILE ||
			path in this.#files.get() ||
			this.#media.get().some(({ name }) => name === path)
		);
	}

	private leaveLostFile() {
		if (!this.has(this.openPath)) {
			this.#openPath.set(MAIN_FILE);
		}
	}

	/** @returns The paths of every file but main.lua, as they are right now. */
	get paths(): string[] {
		return [...Object.keys(this.#files.get()), ...this.#media.get().map(({ name }) => name)];
	}

	private showOnPhone(known: string[]) {
		if (known.some((path) => !this.has(path))) {
			this.restartPhone();
		} else {
			this.syncPhone();
		}
	}

	/** The path of the file in the editor. */
	get openPath(): string {
		return this.#openPath.get();
	}
	set openPath(value: string) {
		this.#openPath.set(value);
		this.relint();
	}

	/** @returns What the file in the editor holds. */
	get text(): string {
		return this.openPath === MAIN_FILE ? this.source : (this.files[this.openPath] ?? '');
	}

	private changedHere() {
		this.#shared?.write(this.folder, this.#media.get());
		this.scheduleHotReload();
	}

	/** Every file of the plugin, its main.lua too. */
	get folder(): PluginFiles {
		return { ...this.#files.get(), [MAIN_FILE]: this.#source.get() };
	}

	private takeFolder({ [MAIN_FILE]: source = '', ...files }: PluginFiles, media: AddonFile[]) {
		const known = this.paths;

		this.#source.set(source);
		this.#files.set(files);
		this.#media.set(media);
		this.leaveLostFile();
		this.scheduleHotReload();
		this.lintSoon();
		this.showOnPhone(known);
	}

	/** True while another studio edits this addon's source live with this one. */
	get coEditing() {
		return this.#coEditing.get() !== undefined;
	}

	/**
	 * Lets another studio edit this plugin's source live, through a code it types in.
	 * @param name The plugin's name.
	 * @param shown Called with the code while the page waits for the other studio.
	 */
	async hostCoEdit(name: string, shown: (code: string) => void) {
		const departures = this.#departures;
		const wire = await hostCoEdit(shown);
		const { shared, depths } = await SharedFiles.of(
			name,
			() => this.edits.states.map(({ source, files }) => ({ ...files, [MAIN_FILE]: source })),
			() => this.edits.states.map(({ media }) => media),
		);

		if (this.#departures !== departures) {
			wire.leave();
			throw new Error('Another addon was opened, so nothing was shared.');
		}

		this.stopCoEdit();
		shared.travel(depths[this.edits.past.length]);
		this.edits.place(depths);
		this.#shared = shared;
		this.changedHere();
		offerFiles(wire, shared);
		this.beginCoEdit(wire, shared);
	}

	/**
	 * Edits another studio's plugin live with it.
	 * @param code The code that studio shows.
	 * @param open Opens the plugin as one of its own, under the storage name it returns.
	 */
	async joinCoEdit(code: string, open: OpenShared) {
		const wire = await joinCoEdit(code);
		const shared = await takeFiles(wire);
		const plugin = await open(shared.read(), shared.name, shared.readMedia());

		if (plugin === undefined || this.#plugin !== plugin) {
			wire.leave();
			throw new Error('Another addon was opened, so the shared one was left.');
		}

		this.#shared = shared;
		this.changedHere();
		this.beginCoEdit(wire, shared);
	}

	/** Ends live co-editing; both studios keep the source as it stands. */
	stopCoEdit() {
		this.#coEditing.get()?.stop();
	}

	private beginCoEdit(wire: Wire, shared: SharedFiles) {
		const session = startCoEdit(wire, shared, {
			apply: (files, media) => this.takeFolder(files, media),
			lost: (lost) => {
				this.deviceNotice = lost
					? 'The connection to the other studio dropped. Reconnecting…'
					: 'Editing live with another studio again.';
			},
			ended: () => {
				if (this.#coEditing.get() === session) {
					this.#coEditing.set(undefined);
					this.deviceNotice = 'Co-editing ended.';
				}
			},
		});

		this.#coEditing.set(session);
		this.deviceNotice = 'Editing live with another studio.';
	}

	/** Ends live co-editing because the plugin leaves the editor, so nothing opened after it reaches the other studio. */
	leaveCoEdit() {
		this.stopCoEdit();
		this.#shared = undefined;
		this.#departures += 1;
	}

	get hotReloading() {
		return this.#hotReload.get() !== undefined;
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
		this.control.become(value);

		if (!fits(value, this.shape)) {
			this.#shape.set('portrait');
			this.control.reshape('portrait');
		}
	}
	/** @returns The shape the phone's screen takes. */
	get shape(): ScreenShape {
		return this.#shape.get();
	}
	/** Turns or unfolds the phone's screen and restarts the phone at the new size. */
	set shape(value: ScreenShape) {
		this.#shape.set(fits(this.platform, value) ? value : 'portrait');
		this.control.reshape(this.shape);
		this.restartPhone();
	}
	get network() {
		return this.#network.get();
	}
	set network(value: NetworkMode) {
		this.#network.set(value);
		this.control.connect(value);
	}
	/** Whether the addon came from someone's link and may not go online yet. */
	get fromLink() {
		return this.#fromLink.get();
	}
	set fromLink(value: boolean) {
		this.#fromLink.set(value);
		this.control.hold(value);
	}
	get denied() {
		return this.#denied.get();
	}
	set denied(value: string[]) {
		this.#denied.set(value);
	}
	/** The older addon API the phone has, or an empty string for the newest. */
	get olderApi() {
		return this.#olderApi.get();
	}
	set olderApi(value: string) {
		this.#olderApi.set(value);
		this.control.age(value || null);
	}
	get locale() {
		return this.#locale.get();
	}
	set locale(value: string) {
		this.#locale.set(value);
		this.control.speak(value);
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
			this.deviceNotice = `${name} is not a gateway recording from whizzler astral dev gateway record.`;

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
	/** A place asked for on the phone, until the editor or History shows it. */
	get place(): StudioPlace | null {
		return this.#place.get();
	}
	set place(value: StudioPlace | null) {
		this.#place.set(value);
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

	/** What the plugin's manifest says beside its name, authors and code. */
	get details(): PluginDetails {
		return this.#details.get();
	}
	set details(details: PluginDetails) {
		this.#details.set(details);
		this.syncPhone();
	}

	/** The plugin's original authors when it was remixed from the marketplace, credited before the studio's author. */
	get authors(): Author[] {
		return this.#authors.get();
	}
	get deviceNotice() {
		return this.#deviceNotice.get();
	}
	set deviceNotice(value: string | null) {
		this.#deviceNotice.set(value);
	}
	/** True while a phone is paired straight to this page over WebRTC. */
	get phoneDirect() {
		return this.#phoneChannel.get() !== undefined;
	}

	/** The Android phone connected to this page by cable, when there is one. */
	get usbPhone() {
		return this.#usbPhone.get();
	}

	/**
	 * Sends what the studio asks of a phone to the one connected by cable, until it is unplugged.
	 * @param phone The phone.
	 */
	useUsbPhone(phone: UsbPhone) {
		this.#usbPhone.get()?.close();
		this.#usbPhone.set(phone);
		void phone.gone.then(() => {
			if (this.#usbPhone.get() === phone) {
				this.#usbPhone.set(undefined);
				this.deviceNotice = 'The phone was unplugged.';
			}
		});
	}

	/**
	 * Pairs a phone straight to this page over WebRTC, through a code the phone opens as a link.
	 * @param shown Called with the code while the page waits for the phone.
	 */
	async pairDirect(shown: (code: string) => void) {
		this.#phoneChannel.get()?.close();
		this.#phoneChannel.set(undefined);

		const channel = await PhoneChannel.pair(shown);

		channel.onClose(() => {
			if (this.#phoneChannel.get() === channel) {
				this.#phoneChannel.set(undefined);
				this.deviceNotice = 'The phone disconnected.';
			}
		});
		this.#phoneChannel.set(channel);
		this.deviceNotice = 'The phone is paired over WebRTC.';
	}

	/**
	 * Streams the paired phone's screen onto a canvas.
	 * @param canvas The canvas to draw on.
	 * @returns The mirror, or undefined when no phone is paired over WebRTC.
	 */
	openMirror(canvas: HTMLCanvasElement): PhoneMirror | undefined {
		const channel = this.#phoneChannel.get();

		return channel && new PhoneMirror(channel.openChannel(MIRROR_LABEL), canvas);
	}

	private bridge(path: string, init?: RequestInit): Promise<Response> {
		const link = [this.#phoneChannel.get(), this.#usbPhone.get()].find((phone) => phone?.open);

		return link ? link.fetch(path, init) : fetch(`${DEVICE_BRIDGE}${path}`, init);
	}

	/**
	 * Tells the paired phone about the draft it wears.
	 * @param body The request, as JSON.
	 * @returns The phone's reply.
	 */
	sendDraft(body: string): Promise<Response> {
		return this.bridge('/draft', {
			method: 'POST',
			headers: { 'Content-Type': 'application/json' },
			body,
		});
	}

	/**
	 * Asks the paired phone which view is drawn at a point.
	 * @param x The point's x as a fraction of the screen's width.
	 * @param y The point's y as a fraction of the screen's height.
	 * @returns The view, or undefined when nothing identifiable is there.
	 */
	async viewAt(x: number, y: number): Promise<PickedView | undefined> {
		const response = await this.bridge('/at', {
			method: 'POST',
			headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ x, y }),
		});

		return response.ok ? pickedView(await response.json()) : undefined;
	}

	/**
	 * Taps the paired phone at a point.
	 * @param x The point's x as a fraction of the screen's width.
	 * @param y The point's y as a fraction of the screen's height.
	 * @returns The view the tap reached, or undefined when nothing took it.
	 */
	async tapAt(x: number, y: number): Promise<PickedView | undefined> {
		const response = await this.bridge('/tap', {
			method: 'POST',
			headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ x, y }),
		});

		return response.ok ? pickedView(await response.json()) : undefined;
	}

	/**
	 * Types into the paired phone's focused composer.
	 * @param text The text to add.
	 * @returns Whether the phone took it.
	 */
	async typeOnPhone(text: string): Promise<boolean> {
		const response = await this.bridge('/type', {
			method: 'POST',
			headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ text }),
		});

		return response.ok;
	}

	/**
	 * The paired phone's view tree, as its development server draws it now.
	 * @returns The tree.
	 */
	async deviceTree(): Promise<JsonValue> {
		const response = await this.bridge('/tree', {
			method: 'POST',
			headers: { 'Content-Type': 'application/json' },
			body: '{}',
		});

		if (!response.ok) {
			throw new Error(await response.text());
		}

		return (await response.json()) as JsonValue;
	}

	get tapRecording() {
		return this.#tapRecording.get();
	}
	async load() {
		const [sdk, permissions] = await Promise.all([
			fetchText('astral.lua'),
			fetchText('permissions.toml'),
		]);

		this.sdkText = sdk;
		this.permissions = permissionsMap(permissions);
		this.entries = apiEntries(sdk);
		this.literals = enumLiterals(sdk);
		this.knownPaths = [...this.entries.values()].map(({ path, kind }) => [path, kind]);
		this.ready = true;
		this.relint();
		this.restartPhone();
	}

	/** The screen the phone shows, or the icon preview. */
	get route(): string {
		return this.#icons.get() ? ICONS : (this.control.phone.route ?? FIRST_ROUTE);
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

	/** Plays the loaded gateway recording, or a short sample, into the phone as Discord would deliver it. */
	playGateway() {
		const recorded = this.#gatewayFixture.get()?.dispatches;

		void this.control.playGateway(recorded);
	}

	/** Compiles and lints the open file away from the page, and shows what that finds unless it changed meanwhile. */
	relint() {
		this.checked = this.check();
	}

	/** @returns The API a file may use. */
	get knownApi() {
		return { entries: this.knownPaths, literals: this.literals };
	}

	private async check() {
		const turn = (this.#checks += 1);
		const main = this.openPath === MAIN_FILE;

		if (!this.ready || (!main && !this.shipsOpenFile())) {
			this.problems = [];

			return;
		}

		const checked = await checkFile(
			main ? this.source : this.text,
			this.knownApi,
			main ? this.control.problem : null,
			{ ...this.files },
		).catch((error: Error) => ({
			cost: undefined,
			warnings: [],
			problems: [{ line: 1, severity: 'error' as const, message: error.message }],
		}));

		if (turn !== this.#checks) {
			return;
		}

		if (main) {
			this.warnings = checked.warnings;
			this.#bytecode.set(checked.cost);
		}

		this.problems = main
			? [...checked.problems, ...this.#accessibility, ...this.#costs, ...this.#bugs]
			: checked.problems;
	}

	/**
	 * Marks the lines where the bug finder saw the addon fail.
	 * @param bugs The marks, in place of the earlier ones.
	 */
	markBugs(bugs: Problem[]) {
		if (bugs.length === 0 && this.#bugs.length === 0) {
			return;
		}

		this.#bugs = bugs;
		this.relint();
	}

	private shipsOpenFile(): boolean {
		return this.openPath.endsWith('.lua') && this.openPath in shippedFiles(this.files);
	}

	private measureCosts() {
		const costs = stageCosts(this.control.activity.entries, this.control.addonId);
		this.#costs = costs.length > 0 ? costHints(this.source, costs) : [];
	}

	private async auditUi(entries: ActivityEntry[]) {
		const audit = ++this.#audits;
		const ui = openedUi(entries);
		const found = ui.length > 0 ? await uiAudit(this.source, ui).catch(() => []) : [];

		if (audit === this.#audits) {
			this.#accessibility = found;
			this.relint();
		}
	}

	edited(source: string) {
		this.source = source;
		this.lintSoon();
		this.syncPhone();
	}

	/**
	 * Takes what was typed into the file in the editor.
	 * @param text The file's text.
	 */
	editedText(text: string) {
		const path = this.openPath;

		this.edits.change({ label: `Typed in ${path}`, burst: `type:${path}` }, () =>
			this.takeText(text),
		);
	}

	private takeText(text: string) {
		if (this.openPath === MAIN_FILE) {
			this.edited(text);

			return;
		}

		this.files = { ...this.files, [this.openPath]: text };
		this.lintSoon();

		if (this.openPath in shippedFiles(this.files)) {
			this.syncPhone();
		}
	}

	/**
	 * Adds a file to the plugin, or replaces one.
	 * @param path Its path.
	 * @param text Its text.
	 */
	keepFile(path: string, text: string) {
		this.edits.change({ label: `Changed ${path}`, burst: `keep:${path}` }, () => {
			this.files = { ...this.files, [path]: text };
		});
		this.syncPhone();
	}

	/**
	 * Changes several files of the plugin in one step.
	 * @param changed The new text of each file, by its path.
	 * @param label What the history calls the change.
	 */
	changeFiles({ [MAIN_FILE]: source, ...files }: PluginFiles, label: string) {
		this.edits.change({ label }, () => {
			if (source !== undefined) {
				this.source = source;
			}

			this.files = { ...this.files, ...files };
		});
		this.relint();
		this.restartPhone();
	}

	/**
	 * Moves a file of the plugin, or deletes it.
	 * @param path Its path.
	 * @param next Its new path, or nothing to delete it.
	 */
	moveFile(path: string, next?: string) {
		const { [path]: text = '', ...others } = this.files;
		const file = this.media.find(({ name }) => name === path);
		const label = next === undefined ? `Deleted ${path}` : `Renamed ${path}`;

		this.edits.change({ label }, () => {
			if (file) {
				this.media = this.media.flatMap((held) =>
					held !== file ? held : next === undefined ? [] : { ...held, name: next },
				);
			} else {
				this.files = next === undefined ? others : { ...others, [next]: text };
			}
		});
		this.restartPhone();
	}

	/**
	 * Adds pictures and sounds to the plugin, in the place of those with the same path.
	 * @param added The files.
	 */
	keepMedia(added: AddonFile[]) {
		const names = new Set(added.map(({ name }) => name));
		const replaced = this.media.some(({ name }) => names.has(name));
		const what = added.length === 1 ? added[0].name : `${added.length} files`;

		this.edits.change({ label: `${replaced ? 'Replaced' : 'Added'} ${what}` }, () => {
			this.media = [...this.media.filter(({ name }) => !names.has(name)), ...added].toSorted(
				(first, second) => (first.name < second.name ? -1 : 1),
			);
		});
		this.syncPhone();
	}

	private lintSoon() {
		clearTimeout(this.pendingLint);
		this.pendingLint = setTimeout(() => this.relint(), LIVE_DELAY_MS);
	}

	/**
	 * Puts new source in the editor.
	 * @param source The complete main.lua.
	 * @param label What the history calls the change.
	 * @param positions Where the flow's steps go with it, unchanged by default.
	 */
	replaceSource(
		source: string,
		label = 'Replaced main.lua',
		positions: Positions = this.flowPositions,
	) {
		this.edits.change({ label }, () => {
			this.source = source;
			this.flowPositions = positions;
		});
		this.relint();
		this.syncPhone();
	}

	/**
	 * Takes a newer version of the open plugin from another tab or computer, as a change that can be undone.
	 * @param source Its main.lua.
	 * @param files Its other files.
	 * @param positions Where the flow's steps go.
	 * @param details Its manifest details.
	 * @param media Its pictures and sounds.
	 */
	takeNewer(
		source: string,
		files: PluginFiles = {},
		positions: Positions = {},
		details: PluginDetails = {},
		media: AddonFile[] = [],
	) {
		const known = this.paths;

		this.edits.change({ label: 'Changed in another tab or browser' }, () => {
			this.#source.set(source);
			this.files = files;

			if (mediaKey(media) !== mediaKey(this.media)) {
				this.media = media;
			}

			this.flowPositions = positions;
		});
		this.#details.set(details);
		this.relint();
		this.showOnPhone(known);
	}

	/**
	 * Moves steps around the flow without changing the code.
	 * @param positions Where every moved step is.
	 * @param label What the history calls the change.
	 */
	arrange(positions: Positions, label: string) {
		this.edits.change({ label }, () => (this.flowPositions = positions));
	}

	/** @returns The plugin as it is now. */
	editState(): EditState {
		return {
			source: this.#source.get(),
			files: this.#files.get(),
			media: this.#media.get(),
			positions: this.#flowPositions.get(),
			path: this.openPath,
			depth: this.#shared?.depth,
		};
	}

	private take(state: EditState) {
		if (this.#shared && state.depth !== undefined) {
			this.#shared.travel(state.depth);

			const { [MAIN_FILE]: source, ...files } = this.#shared.read();

			this.#source.set(source);
			this.#files.set(files);
			this.#media.set(this.#shared.readMedia());
		} else {
			this.#source.set(state.source);
			this.#files.set(state.files);
			this.#media.set(state.media);
		}

		this.#flowPositions.set(state.positions);
	}

	private restore(state: EditState | undefined, known = this.paths) {
		if (!state) {
			return;
		}

		this.take(state);
		this.#openPath.set(this.has(state.path) ? state.path : MAIN_FILE);
		this.changedHere();
		this.relint();
		this.showOnPhone(known);
	}

	/** Takes back the last change to the plugin's code, files or flow. */
	undo() {
		this.restore(this.edits.undo());
	}

	/** Makes the change that was undone last again. */
	redo() {
		this.restore(this.edits.redo());
	}

	/**
	 * Goes to a point in the history.
	 * @param steps How many changes to go back, or forward when negative.
	 */
	travel(steps: number) {
		const known = this.paths;
		let state: EditState | undefined;

		for (let left = Math.abs(steps); left > 0; left -= 1) {
			state = (steps > 0 ? this.edits.undo() : this.edits.redo()) ?? state;

			if (state) {
				this.take(state);
			}
		}

		this.restore(state, known);
	}

	/**
	 * Puts new source in the editor and waits until the sim has loaded it, for the AI pair.
	 * @param source The complete main.lua.
	 */
	async runSource(source: string) {
		this.edits.change({ label: 'Changed by the AI pair' }, () => (this.source = source));
		this.relint();
		clearTimeout(this.coreTimer);
		await this.control.reload();
		this.relint();
	}

	/** Loads the plugin as it is now into the phone. */
	run() {
		this.relint();
		clearTimeout(this.coreTimer);
		void this.control.reload();
	}

	formatted(): string {
		return this.openPath.endsWith('.lua') ? format(this.text) : this.text;
	}

	open(
		source: string,
		positions: Positions = {},
		authors: Author[] = [],
		plugin = 'draft',
		files: PluginFiles = {},
		details: PluginDetails = {},
		media: AddonFile[] = [],
	) {
		if (plugin !== this.#plugin) {
			this.leaveCoEdit();
		}

		this.#plugin = plugin;
		this.edits.clear();
		this.#openPath.set(MAIN_FILE);
		this.#files.set({ ...files });
		this.#media.set(media);
		this.source = source;
		this.flowPositions = positions;
		this.#authors.set(authors);
		this.#details.set(details);
		this.relint();
		this.restartPhone();
	}

	/** Lets an addon from a link go online, and starts it again so its first requests are answered. */
	letOnline() {
		this.fromLink = false;
		this.restartPhone();
	}

	loadExample(name: string) {
		this.fromLink = false;
		this.open(examples[name] ?? this.source, {}, [], `example:${name}`);
	}

	apiVersion(): string {
		return apiVersion();
	}

	/**
	 * The addon API versions before the newest.
	 * @returns The versions, newest first.
	 */
	olderApis(): string[] {
		return this.ready ? apiVersions().filter((version) => version !== this.apiVersion()) : [];
	}

	permissionsOf(source: string): string[] {
		return permissionsFor(source, this.permissions);
	}

	/** @returns All the code the plugin runs, to find out what it needs. */
	get code(): string {
		return pluginCode(this.source, this.files);
	}

	reset() {
		this.relint();
		this.restartPhone();
	}

	/**
	 * Starts the phone engine the first time the phone is on screen, so the editor engine loads first.
	 * @param shown Whether the phone is on screen.
	 */
	showPhone(shown: boolean) {
		const first = shown && !this.#phoneShown;

		this.#phoneShown ||= shown;

		if (first) {
			this.restartPhone();
		}
	}

	private restartPhone() {
		if (this.ready && this.#phoneShown) {
			void this.control.start().catch(() => undefined);
		}
	}

	/**
	 * Sends the plugin to a phone through `whizzler astral dev bridge`.
	 * @param name The plugin's name.
	 * @returns True when the device took it.
	 */
	/**
	 * Runs Lua in the plugin on the paired phone through `whizzler astral dev bridge`, answering the shapes of its values.
	 * @param name The plugin's name, as it was pushed.
	 * @param code The Lua.
	 * @returns Core's `/eval` answer text.
	 */
	async evalOnDevice(name: string, code: string): Promise<string> {
		const response = await this.bridge(`/eval`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify({ plugin: deviceId(name), code }),
		});
		const reply = (await response.json()) as { result?: string; error?: string };

		return reply.result ?? `error: ${reply.error ?? response.statusText}`;
	}

	/**
	 * Saves a notebook's kept cells as a plugin folder, zipped.
	 * @param name The plugin's name.
	 * @param main Its main.lua.
	 */
	exportNotebook(name: string, main: string) {
		const built = manifest({
			name,
			api: neededApi(main),
			permissions: this.permissionsOf(main),
			authors: this.authors,
			author: this.signedIn(),
		});

		download(
			zip([
				{ name: `${built.id}/manifest.toml`, text: built.text },
				{ name: `${built.id}/main.lua`, text: main },
			]),
			`${built.id}.zip`,
		);
	}

	async pushToDevice(name: string): Promise<boolean> {
		const built = manifest({
			name,
			id: deviceId(name),
			details: this.details,
			api: neededApi(this.code),
			permissions: this.permissionsOf(this.code),
			authors: this.authors,
			author: this.signedIn(),
		});

		try {
			const since = await this.latestPhoneLogId().catch(() => 0);
			const sent = await this.sendPush(
				JSON.stringify({
					manifest: built.text,
					main: this.source,
					modules: shippedFiles(this.files),
					assets: pushedMedia(this.media),
				}),
			);

			this.deviceNotice = sent.ok
				? `Pushed ${built.id} to the device.`
				: `The device refused the push: ${sent.text}`;

			if (sent.ok) {
				void this.followPhoneLog(built.id, since);
			}

			return sent.ok;
		} catch {
			this.deviceNotice =
				'No device bridge is running. Start one with whizzler astral dev bridge, then push again.';

			return false;
		}
	}

	async toggleHotReload(name: string) {
		clearTimeout(this.hotReloadTimer);

		if (this.hotReloading) {
			this.#hotReload.set(undefined);
			this.devStream?.close();
			this.devStream = undefined;
			this.deviceNotice = 'Hot reload is off.';

			return;
		}

		this.#hotReload.set(name);

		if (!(await this.pushToDevice(name))) {
			this.#hotReload.set(undefined);
		}
	}

	private scheduleHotReload() {
		const name = this.#hotReload.get();

		if (name === undefined) {
			return;
		}

		clearTimeout(this.hotReloadTimer);
		this.hotReloadTimer = setTimeout(() => void this.pushToDevice(name), HOT_RELOAD_PAUSE_MS);
	}

	private async sendPush(body: string): Promise<PushOutcome> {
		const stream = this.phoneDirect ? undefined : await this.openDevStream();

		if (stream) {
			try {
				const reply = await stream.push(body);

				return { ok: reply.ok, text: (reply.ok ? reply.reply : reply.error) ?? '' };
			} catch {
				this.devStream = undefined;
			}
		}

		const response = await this.bridge(`/push`, {
			method: 'POST',
			headers: { 'Content-Type': 'application/json' },
			body,
		});

		return { ok: response.ok, text: await response.text() };
	}

	private async openDevStream(): Promise<DevStream | undefined> {
		if (this.devStream) {
			return this.devStream;
		}

		const stream = await DevStream.open(DEVICE_BRIDGE);

		if (stream) {
			this.devStream = stream;
			void stream.closed.finally(() => {
				if (this.devStream === stream) {
					this.devStream = undefined;
				}
			});
		}

		return stream;
	}

	private async latestPhoneLogId(): Promise<number> {
		const response = await this.bridge(`/logs?since=0`);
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
				const response = await this.bridge(`/logs?since=${since}`);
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

		const transport = this.phoneDirect
			? undefined
			: await openLogStream(DEVICE_BRIDGE, from, (entries) => {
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
		const response = await this.bridge(`/presses?after=${after}`);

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

	get sessionRecording() {
		return this.#sessionRecording.get();
	}
	get realSession() {
		return this.#realSession.get();
	}

	private async recordGateway(on: boolean): Promise<unknown> {
		const response = await this.bridge('/gateway/record', {
			method: 'POST',
			body: JSON.stringify({ on }),
		});

		return response.json();
	}

	/**
	 * Starts recording a real session on the paired phone: its gateway dispatches and the controls pressed.
	 * @returns True when the phone started recording.
	 */
	async startSessionRecording(): Promise<boolean> {
		let after: number;

		try {
			after = (await this.presses(0)).presses?.at(-1)?.sequence ?? 0;
			await this.recordGateway(true);
		} catch {
			this.deviceNotice = 'Pair a phone and start the device bridge to record a session.';

			return false;
		}

		const started = performance.now();
		this.sessionPresses = [];
		this.#sessionRecording.set(true);
		this.deviceNotice =
			"Recording the phone's gateway and presses. Run the command again to stop.";

		const poll = async () => {
			if (!this.#sessionRecording.get()) {
				return;
			}

			try {
				for (const press of (await this.presses(after)).presses ?? []) {
					after = press.sequence;
					this.sessionPresses.push({
						after: Math.round(performance.now() - started),
						identifier: press.identifier,
					});
				}
			} catch {
				void this.stopSessionRecording();
				this.deviceNotice = 'Lost the phone while recording a session.';

				return;
			}

			this.sessionTimer = setTimeout(() => void poll(), TAP_POLL_MS);
		};

		this.sessionTimer = setTimeout(() => void poll(), TAP_POLL_MS);

		return true;
	}

	/**
	 * Stops recording and keeps the session for replay in the simulator.
	 * @returns The recorded session, or undefined when nothing was recorded.
	 */
	async stopSessionRecording(): Promise<RealSession | undefined> {
		clearTimeout(this.sessionTimer);
		this.#sessionRecording.set(false);
		const gateway = await this.recordGateway(false).catch(() => []);
		const recorded = realSession(gateway, { presses: this.sessionPresses });
		this.sessionPresses = [];

		if (!recorded) {
			this.deviceNotice = 'Nothing happened on the phone while recording.';

			return undefined;
		}

		this.#realSession.set(recorded);
		this.deviceNotice = `Recorded ${recorded.dispatches.length} gateway dispatches and ${recorded.presses.length} presses.`;

		return recorded;
	}

	/** Replays the recorded real session in the simulator. */
	replayRealSession() {
		const recorded = this.#realSession.get();

		if (recorded) {
			void this.control.replaySession(recorded);
		}
	}

	/**
	 * The paired phone's screen through `whizzler astral dev bridge`.
	 * @returns A PNG data URL, or null when the phone could not capture it.
	 */
	async deviceScreen(): Promise<string | null> {
		const response = await this.bridge(`/screenshot`).catch(() => null);
		const reply = (await response?.json().catch(() => null)) as { png_base64?: string } | null;

		return reply?.png_base64 ? `data:image/png;base64,${reply.png_base64}` : null;
	}

	async captureDeviceScreen(name: string): Promise<boolean> {
		try {
			const response = await this.bridge(`/screenshot`);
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
				'No device bridge is running. Start one with whizzler astral dev bridge, then capture again.';

			return false;
		}
	}

	/**
	 * The plugin as the phone loads it, without the permissions the studio denies.
	 * @param state The code to take, what is in the editor by default.
	 * @returns The plugin's files.
	 */
	addon(state: Pick<EditState, 'source' | 'files' | 'media'> = this.editState()) {
		const modules = shippedFiles(state.files);
		const permissions = this.permissionsOf(this.code).filter(
			(permission) => !this.denied.includes(permission),
		);
		const built = manifest({
			name: 'Addon studio',
			details: phoneDetails(this.details),
			api: this.olderApi || this.apiVersion(),
			permissions,
			authors: this.authors,
		});

		return {
			id: built.id,
			manifest: built.text,
			main: state.source,
			modules,
			media: state.media,
			disk: this.#plugin,
			files: [
				{ name: `${built.id}/manifest.toml`, text: built.text },
				{ name: `${built.id}/main.lua`, text: state.source },
				...Object.entries(modules).map(([path, text]) => ({
					name: `${built.id}/${path}`,
					text,
				})),
				...state.media.map(({ name, bytes }) => ({ name: `${built.id}/${name}`, bytes })),
			],
		};
	}

	private syncPhone() {
		clearTimeout(this.coreTimer);
		this.coreTimer = setTimeout(() => void this.control.reload(), CORE_SYNC_MS);
	}

	/**
	 * Ties the phone's storage to a plugin, once a draft is saved as one.
	 * @param plugin The plugin's id.
	 */
	keepAs(plugin: string) {
		this.#plugin = plugin;
		void this.control.phone.save(plugin);
	}

	/**
	 * Downloads what happened on the phone as a scenario for `whizzler astral e2e`.
	 * @param name The scenario's name.
	 * @param from The moment to start after.
	 * @returns What to tell about it.
	 */
	async saveScenario(name: string, from: number): Promise<string> {
		const { text, missed } = await this.control.scenario(name, `studio.${slug(name)}`, from);
		const file = `${slug(name)}.toml`;

		download(new Blob([text], { type: 'application/toml' }), file);

		return missed.length > 0
			? `Saved ${file} without ${[...new Set(missed)].join(', ')}: those have no name to repeat them by.`
			: `Saved ${file}. Run it beside the exported addon with whizzler astral e2e ${file}.`;
	}

	/**
	 * The text of one of the plugin's Lua files.
	 * @param path Its path.
	 * @returns The text, or an empty one when there is no such file.
	 */
	textOf(path: string): string {
		return path === MAIN_FILE ? this.source : (this.files[path] ?? '');
	}

	/**
	 * Adds the pinned call to the plugin's tests, and runs that test.
	 * @returns What to tell about it.
	 */
	async savePinnedTest(): Promise<string> {
		try {
			const text = await this.pins.test();

			if (text === undefined) {
				return 'There is no pinned call to save.';
			}

			const file = `tests/${slug(this.pins.pin?.target.name ?? 'pinned')}-pinned-test.lua`;
			this.keepFile(file, text);
			const { runTests } = await import('./testing/run-tests');
			const results = await runTests({
				...shippedFiles(this.files),
				[MAIN_FILE]: this.source,
				[file]: text,
			});
			const failed = results.find((result) => !result.ok);

			return failed
				? `Saved ${file}, but it fails without a phone: ${failed.error ?? 'it gives back something else'}`
				: `Saved ${file}. It passes, and the Tests tab runs it with the others.`;
		} catch (error) {
			return (error as Error).message;
		}
	}

	/**
	 * Downloads what happened on the phone as a plugin test for the addon's tests folder.
	 * @param name The test's name.
	 * @param from The moment to start after.
	 * @returns What to tell about it.
	 */
	async savePluginTest(name: string, from: number): Promise<string> {
		const { text, missed } = await this.control.pluginTest(from);
		const file = `${slug(name)}-session-test.lua`;

		download(new Blob([text], { type: 'text/x-lua' }), file);

		return missed.length > 0
			? `Saved ${file} without ${[...new Set(missed)].join(', ')}: a plugin test replays gateway events only.`
			: `Saved ${file}. Put it in the addon's tests folder and run whizzler astral test --only lua.`;
	}
}
