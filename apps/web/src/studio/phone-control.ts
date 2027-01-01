import type { BridgeCall } from './debugging/bridge-calls';
import type { JsonObject, JsonValue } from '~/json';
import type { CloudProfile } from './workspace/cloud';

import { NO_ACTIVITY, type Activity, type ActivityEntry } from './activity';
import { sampleGateway, type GatewayDispatch, type GatewayPlace } from './sim/gateway';
import { eraseDisk } from './engine/phone-disk';
import { SimulatedPhone, type PhoneEffect, type PhoneFile, type PhoneStart } from './engine/phone';
import type { NetworkName } from './engine/network-profiles';
import type { ContrastFailure } from './engine/rust/core-app-ui-audit.gen';
import type { ObjectChange } from './engine/rust/phone-simulator-objects.gen';
import type {
	CaughtCall,
	ObjectCommand,
	ReadObjects,
	SilenceCommand,
	TimelineCommand,
	TimelineReply,
} from './engine/rust/studio-phone.gen';
import type { ObjectPlace } from './engine/rust/world-objects.gen';
import { belongsTo, sourceLine, type PhoneLine } from './device-log';
import { cell } from './cell';
import { localZone } from './discord-data/zone-changes';
import { askRules } from './workspace/project-rules';
import { type Act, type Choice, usualConditions } from './phone-conditions';
import { mirroredServer } from './mirrored-server';
import type { AddonFile } from './workspace/addon-files';
import { pushedMedia } from './workspace/plugin-media';
import { type LineRequest, MemberLines } from './ai/member-lines';
import type { CrowdChoice } from './world-seed';
import { type Cover, NotificationCenter, type PostedNotification } from './notification-center';
import { displaySize, type Display, type ScreenShape } from './phone-size';
import { addGeneratedImage } from './sim/icons';
import { CallSound, type CallState } from './sim/call-sound';
import { phoneFile } from './sim/phone-files';
import { cutMedia, mayLoad } from './sim/phone-media';
import { download } from './export';
import { listenToMotion } from './sim/tilt';
import { setLessMotion } from './sim/less-motion';
import { appsOnPhone, installApp } from './sim/phone-apps';
import { PhoneSounds } from './sim/phone-sounds';
import { playVoice, stopVoice } from './sim/voice-player';
import { type PackageFiles, readDataPackage } from './sim/data-package';
import type { Chain, Moment, PastScreen, WrittenScenario } from './journal';
import type { PhonePlatform } from './session';
import type { WorldFacts } from './world-panel';
import type { Why } from './why';
import type * as LuaPins from './engine/rust/lua-pins.gen';
import type { Made } from './engine/rust/phone-pinned.gen';
import { answersFor, keepAnswers } from './debugging/kept-answers';
import type { Pin, PinTarget } from './debugging/pins';
import type { Exchange, KeptAnswer } from './engine/rust/phone-har.gen';
import { chunkOf } from './workspace/plugin-files';
import type { Trail, WordQuestion } from './word-trail';
import { LiveValues } from './debugging/live-values';
import type { Walk } from './flow/way';
import type { Callback, Explained, Replay, Silence } from './debugging/silence';
import type { DriveStep, RealSession } from './real-session';
import type { PackFontRequest } from './engine/phone-worker';
import released from '../../../../version.txt?raw';

export type Buzz = { at: number; intensity: number; duration: number };

export type PhoneLook = { theme: string; shader: string; emoji: string };
export type PhoneAddon = {
	id: string;
	files: PhoneFile[];
	manifest: string;
	main: string;
	modules: Record<string, string>;
	media: AddonFile[];
	disk: string;
};

export type { ContrastFailure };

/** A text of an addon whose words change places when a name in it runs from right to left. */
export type ScrambledText = {
	node: number;
	addon: string;
	offset: number | null;
	text: string;
	shown: string;
	meant: string;
};

export type CrawledScreen = {
	route: string;
	opened: boolean;
	errors: string[];
	unsimulated: string[];
	contrast: ContrastFailure[];
	scrambled: ScrambledText[];
};

export type CrawlReport = { screens: CrawledScreen[] };

/** Something the phone asks the person at it, which the studio shows over the screen. */
export type PhoneQuestion =
	| { kind: 'alert'; title: string; message: string; buttons: string[] }
	| { kind: 'text'; request: number; title: string; value: string; maximum: number }
	| { kind: 'date'; request: number; spec: JsonObject }
	| { kind: 'file'; request: number; extensions: string[] }
	| { kind: 'camera'; request: number; front: boolean; maximum: number }
	| { kind: 'recorder'; request: number; seconds: number }
	| { kind: 'share'; text: string; name: string | null; data: string | null };

type PushReply = { id?: string; running?: boolean; error?: string | null };

const MAX_NOTES = 200;
const ACTIVITY_POLL_MS = 400;
const MAIN_FILE = 'main.lua:';
const LAST_BATCH = 100_000;

/** How far a test from `tests/phone` got on the phone, and what it did since the last news. */
export type PhoneTestNews = {
	steps: { line: number; act: string; about: string }[];
	progress:
		| { state: 'running'; line: number }
		| { state: 'passed' }
		| { state: 'failed'; line: number; message: string };
};

export type PackageServer = { id: string; name: string; messages: number };

/** The Discord data package the simulated phone starts from, and the servers it holds. */
export type DataPackage = {
	name: string;
	server: string | null;
	servers: PackageServer[];
	channels: number;
};

type PackageRead = {
	server: string | null;
	servers: PackageServer[];
	snapshot: JsonObject & { channels: JsonValue[]; people: Record<string, JsonObject> };
};

async function encoded(file: File): Promise<string> {
	let binary = '';

	for (const byte of new Uint8Array(await file.arrayBuffer())) {
		binary += String.fromCharCode(byte);
	}

	return btoa(binary);
}

function countEntries(har: JsonValue): number {
	const log = (har as JsonObject | null)?.log as JsonObject | undefined;

	return Array.isArray(log?.entries) ? log.entries.length : 0;
}

function pngUrl(base64: string): string {
	const bytes = Uint8Array.from(atob(base64), (character) => character.charCodeAt(0));

	return URL.createObjectURL(new Blob([bytes], { type: 'image/png' }));
}

function unusedBy(plugins: JsonValue | undefined, id: string): string[] {
	if (!Array.isArray(plugins)) return [];

	const report = plugins.find(
		(plugin) =>
			typeof plugin === 'object' &&
			plugin !== null &&
			!Array.isArray(plugin) &&
			plugin.id === id,
	) as JsonObject | undefined;
	const unused = report?.unused;

	return Array.isArray(unused) ? unused.filter((name) => typeof name === 'string') : [];
}

function phoneFiles(addon: PhoneAddon | undefined): PhoneFile[] {
	return (addon?.files ?? []).map((file) => ({ ...file, name: `plugins/${file.name}` }));
}

function screenOf({ radius: _radius, ...screen }: Display) {
	return screen;
}

/** Runs the studio's addon on the simulated phone and answers what the phone asks of the computer. */
export class PhoneControl {
	readonly phone = new SimulatedPhone();
	#question = cell<PhoneQuestion | null>(null);
	#stopRecording: ((request: number) => void) | null = null;
	#notes = cell<PhoneLine[]>([]);
	#unsupported = cell<string[]>([]);
	#unusedPermissions = cell<string[]>([]);
	#problem = cell<string | null>(null);
	#profile: CloudProfile | null = null;
	#session: string | null = null;
	#look: PhoneLook = { theme: '', shader: '', emoji: '' };
	#font: PackFontRequest = { family: null, faces: [] };
	#buildPalette: string | null = null;
	#replay = cell<JsonValue | null>(null);
	#buzz = cell<Buzz | null>(null);
	#lines?: MemberLines;
	readonly notifications = new NotificationCenter();
	#conditions = cell(usualConditions());
	#id = '';
	#addon?: () => PhoneAddon;
	#capture?: Uint8Array;
	#testing?: (news: PhoneTestNews) => void;
	#server?: Promise<JsonObject | null>;
	#packageFiles?: PackageFiles;
	#dataPackage = cell<DataPackage | null>(null);
	#packageMe: JsonObject | null = null;
	#starting?: Promise<void>;
	#again = false;
	#calls = new CallSound();
	#sounds = new PhoneSounds();
	/** The last values beside the addon's lines. */
	readonly values = new LiveValues((command, about) =>
		this.askInstruments({ command, ...about }),
	);
	#answers = cell<{ plugin: string; answers: KeptAnswer[] } | undefined>(undefined);
	#activity = cell<Activity>(NO_ACTIVITY);
	#watching?: ReturnType<typeof setTimeout>;
	#playing = 0;
	#problemChanged?: () => void;
	#activityChanged?: (entries: ActivityEntry[]) => void;
	#themeChosen?: (theme: string) => void;

	constructor() {
		this.phone.onEffect((effect) => this.perform(effect));
	}

	get question() {
		return this.#question.get();
	}

	/** What the addon logged, and what the phone was asked to do outside the screen or could not simulate. */
	get notes() {
		return this.#notes.get();
	}

	/** What the addon used since it started that only a real phone can answer for. */
	get unsupported() {
		return this.#unsupported.get();
	}

	/** Permissions the addon declares but has not used since it started. */
	get unusedPermissions() {
		return this.#unusedPermissions.get();
	}

	/** Why the addon does not run, when it does not. */
	get problem() {
		return this.#problem.get();
	}

	/** What core recorded the addon doing. */
	get activity() {
		return this.#activity.get();
	}

	/**
	 * Listens for the addon failing or recovering.
	 * @param listener Called on each change.
	 */
	onProblem(listener: () => void) {
		this.#problemChanged = listener;
	}

	/**
	 * Listens for a theme picked in the phone's own settings.
	 * @param listener Receives the app theme's name or the gradient's id.
	 */
	onTheme(listener: (theme: string) => void) {
		this.#themeChosen = listener;
	}

	/**
	 * Listens to what the addon does.
	 * @param listener Receives everything recorded so far, on each change.
	 */
	onActivity(listener: (entries: ActivityEntry[]) => void) {
		this.#activityChanged = listener;
	}

	/**
	 * Fires a waiting timer at once.
	 * @param timer The timer's id.
	 */
	async fire(timer: number) {
		await this.readActivity({ fire: timer });
	}

	/**
	 * Delivers gateway events to the phone, spaced as they were recorded.
	 * @param recorded The events, or undefined for a sample in the open channel.
	 */
	async playGateway(recorded?: GatewayDispatch[]) {
		const dispatches =
			recorded ?? sampleGateway((await this.phone.tool('phone_facts', null)) as GatewayPlace);

		await this.drive({ dispatches });
	}

	/**
	 * Replays a session recorded on a real phone: its gateway dispatches and its presses, spaced as they happened.
	 * @param recorded The session.
	 */
	async replaySession(recorded: RealSession) {
		await this.drive(recorded);
	}

	private async drive(recording: RealSession | { dispatches: GatewayDispatch[] }) {
		const playing = ++this.#playing;
		const steps = (await this.phone.tool('drive_steps', recording)) as DriveStep[];

		for (const step of steps) {
			setTimeout(() => {
				if (playing === this.#playing && this.phone.on) {
					void this.phone
						.dev(step.method, step.route, step.body)
						.catch((error: Error) =>
							this.note(`${step.route} failed: ${error.message}`),
						);
				}
			}, step.after);
		}
	}

	/**
	 * Reads who and what is on the simulated Discord.
	 * @returns Its people, channels and the open channel's newest messages.
	 */
	async world(): Promise<WorldFacts> {
		return (await this.phone.tool('phone_facts', null)) as WorldFacts;
	}

	/**
	 * Reads what happened on the phone.
	 * @param after The moment to read on from, or 0 for everything.
	 * @returns The moments after it, oldest first.
	 */
	async journal(after: number): Promise<Moment[]> {
		return (await this.phone.tool('phone_journal', { kind: 'list', after })) as Moment[];
	}

	/**
	 * Asks which addon added or changed a node and the ones around it.
	 * @param node The node on the screen.
	 * @returns What changed, from the node outwards.
	 */
	async why(node: number): Promise<Why> {
		return (await this.phone.tool('phone_why', node)) as Why;
	}

	/**
	 * Asks where a word on the screen came from.
	 * @param question The word, and the node or text it is in.
	 * @returns Every step back to its source, or null while the phone does not follow text.
	 */
	async cameFrom(question: WordQuestion): Promise<Trail | null> {
		return (await this.phone.tool('phone_came_from', question)) as Trail | null;
	}

	/**
	 * The requests core made to the phone's platform side after a call already seen.
	 * @param after The id of the last call seen, 0 for all that are kept.
	 * @returns The calls, oldest first.
	 */
	async bridgeCalls(after: number): Promise<BridgeCall[]> {
		return (await this.phone.tool('phone_bridge', { after })) as BridgeCall[];
	}

	/**
	 * Shows the screen as it was at a moment.
	 * @param moment The moment.
	 * @returns The screen and how it changed, or null when it is forgotten.
	 */
	async look(moment: number): Promise<PastScreen | null> {
		const past = (await this.phone.tool('phone_journal', {
			kind: 'look',
			moment,
		})) as PastScreen | null;

		this.phone.recall(past?.frame ?? null);

		return past;
	}

	/**
	 * Reads, changes or plays a scenario as a timeline.
	 * @param command What to do.
	 * @returns The scenario's text and blocks, or how far playing has come.
	 */
	async timeline(command: TimelineCommand): Promise<TimelineReply> {
		return this.phone.tool('phone_timeline', command);
	}

	/**
	 * Reads what a moment set in motion, also what came after later moments.
	 * @param moment The moment.
	 * @returns Its callbacks, calls and changes of the screen.
	 */
	async chain(moment: number): Promise<Chain> {
		return (await this.phone.tool('phone_journal', { kind: 'chain', moment })) as Chain;
	}

	/**
	 * Writes what happened as a scenario for `whizzler astral e2e`.
	 * @param name The scenario's name.
	 * @param folder The exported addon's folder.
	 * @param from The moment to start after.
	 * @returns Its text and the moments it cannot repeat.
	 */
	async scenario(name: string, folder: string, from: number): Promise<WrittenScenario> {
		return (await this.phone.tool('phone_journal', {
			kind: 'scenario',
			name,
			folder,
			from,
			to: Number.MAX_SAFE_INTEGER,
		})) as WrittenScenario;
	}

	/**
	 * Writes what happened as a plugin test: the gateway events replayed into a recording stand-in, and the calls the addon made after each.
	 * @param from The moment to start after.
	 * @returns Its text and the moments it cannot repeat.
	 */
	async pluginTest(from: number): Promise<WrittenScenario> {
		return (await this.phone.tool('phone_journal', {
			kind: 'plugin_test',
			plugin: this.addonId,
			from,
			to: Number.MAX_SAFE_INTEGER,
		})) as WrittenScenario;
	}

	/**
	 * Does something as another person on the simulated Discord.
	 * @param command Who does what.
	 * @returns What came of it.
	 */
	act(command: JsonObject): Promise<JsonValue> {
		return this.phone.tool('phone_act', command);
	}

	/**
	 * Lets someone else write a text in the open channel, so that addons search it.
	 * @param content The text.
	 */
	async post(content: string) {
		const { me, people } = await this.world();
		const author = people.find((person) => person.id !== me && !person.bot);

		if (author) {
			await this.act({ user: author.id, kind: 'message', content, reply: '' });
		}
	}

	/**
	 * Reads objects of the simulated Discord, by their place or by a node on the screen that shows them.
	 * @param command What to read.
	 * @returns The objects, and whether a change can be undone.
	 */
	async objects(
		command: Extract<ObjectCommand, { command: 'at' | 'read' }>,
	): Promise<ReadObjects> {
		return (await this.phone.tool('phone_object', command)) as ReadObjects;
	}

	/**
	 * Changes a field of an object on the simulated Discord, which tells addons as Discord would.
	 * @param change The object, its field and the new value.
	 */
	async editObject(change: ObjectChange) {
		await this.phone.tool('phone_object', { command: 'edit', change });
	}

	/** Takes back the last change of a field. */
	async undoObject() {
		await this.phone.tool('phone_object', { command: 'undo' });
	}

	/**
	 * Finds where the screen shows an object.
	 * @param place The object.
	 * @returns The nodes.
	 */
	async nodesShowing(place: ObjectPlace): Promise<number[]> {
		return (await this.phone.tool('phone_object', { command: 'showing', place })) as number[];
	}

	/**
	 * Asks the addon's line debugger.
	 * @param command The command.
	 * @returns Its answer.
	 */
	async debug<T>(command: string): Promise<T> {
		const { body } = await this.phone.dev('POST', '/debug', { command, chunk: this.#id });

		return body as T;
	}

	/**
	 * Runs Lua in the addon the phone runs, answering the shapes of the values it returns.
	 * @param code The Lua.
	 * @returns Core's `/eval` answer text.
	 */
	async evalShapes(code: string): Promise<string> {
		const { body } = await this.phone.dev('POST', '/eval', {
			plugin: this.#id,
			code,
			shapes: true,
		});
		const reply = body as { result?: string; error?: string };

		return reply.result ?? `error: ${reply.error ?? 'no answer'}`;
	}

	/** @returns The id of the addon the phone runs, which names its main.lua chunk. */
	get addonId(): string {
		return this.#id;
	}

	/**
	 * Asks core's instruments: `start` begins sampling the stack, counting lines and following each heap, `stop` returns what they found, `heap` walks one addon's Lua heap.
	 * @param command The command.
	 * @param plugin The addon a `heap` snapshot walks.
	 * @returns Its answer.
	 */
	instrument<T>(command: 'start' | 'stop' | 'heap', plugin?: string): Promise<T> {
		return this.askInstruments<T>({ command, plugin: plugin ?? '' });
	}

	private async askInstruments<T>(request: JsonObject): Promise<T> {
		const { body } = await this.phone.dev('POST', '/instrument', request);

		return body as T;
	}

	/**
	 * Keeps the last value of each local beside its line, or stops keeping them.
	 * @param shown Whether to keep them.
	 */
	async showValues(shown: boolean) {
		const kept = this.values.wanted;

		this.values.shown = shown;
		await this.keepValues(kept && !shown);
	}

	/**
	 * Follows an expression of the addon while the phone is used, or stops following it.
	 * @param text The expression, such as `#waiting`.
	 * @param on Whether to follow it.
	 */
	async follow(text: string, on: boolean) {
		const kept = this.values.wanted;

		if (on) {
			this.values.follow(text);
		} else {
			this.values.unfollow(text);
		}

		await this.keepValues(kept);
	}

	private async keepValues(kept: boolean) {
		const { wanted, expressions } = this.values;

		if (!this.phone.on) {
			return;
		}

		if (kept && wanted) {
			await this.askInstruments({ command: 'follow', expressions });

			return;
		}

		await this.askInstruments(
			wanted ? { command: 'watch', plugin: this.#id, expressions } : { command: 'unwatch' },
		);

		if (wanted) {
			await this.reload();
		}
	}

	/**
	 * Says which addon the phone runs.
	 * @param addon Builds the addon's files as they are now.
	 */
	runs(addon: () => PhoneAddon) {
		this.#addon = addon;
	}

	/**
	 * Puts a signed-in Discord profile on the phone.
	 * @param profile The profile, or null for the sample one.
	 */
	signIn(profile: CloudProfile | null) {
		if (JSON.stringify(profile) === JSON.stringify(this.#profile)) {
			return;
		}

		this.#profile = profile;
		this.restartIfOn();
	}

	/**
	 * Lets the phone send requests browsers block through the signed-in account.
	 * @param session The account's session, or null when signed out.
	 */
	relayFor(session: string | null) {
		this.#session = session;
		this.phone.signIn(session);
	}

	/**
	 * Dresses the phone in the studio's theme and emoji.
	 * @param look The theme's source, the shader as JSON and the emoji pictures.
	 */
	wear(look: PhoneLook) {
		if (
			look.theme === this.#look.theme &&
			look.shader === this.#look.shader &&
			look.emoji === this.#look.emoji
		) {
			return;
		}

		this.#look = look;

		if (this.phone.on) {
			this.phone
				.tool('phone_style', look)
				.catch((error: Error) => this.note(`The theme did not apply: ${error.message}`));
		}
	}

	/**
	 * Lays the phone's text out and draws it in a font pack's faces.
	 * @param font The pack's family and faces, or a null family for Discord's own font.
	 */
	useFont(font: PackFontRequest) {
		if (JSON.stringify(font) === JSON.stringify(this.#font)) {
			return;
		}

		this.#font = font;

		if (this.phone.on) {
			void this.applyFont();
		}
	}

	/**
	 * Draws the phone in another Discord build's colours, or back in the captured build's.
	 * @param palette The build's Phoenix palette as TOML, or null for the build the screens were captured in.
	 */
	useBuildPalette(palette: string | null) {
		if (palette === this.#buildPalette) {
			return;
		}

		this.#buildPalette = palette;

		if (this.phone.on) {
			void this.applyBuildPalette();
		}
	}

	private applyBuildPalette(): Promise<void> {
		return this.phone.tool('phone_build_palette', { palette: this.#buildPalette }).then(
			() => undefined,
			(error: Error) =>
				this.note(`The Discord build's colours did not apply: ${error.message}`),
		);
	}

	private applyFont(): Promise<void> {
		return this.phone
			.tool('text_pack_font', this.#font)
			.then(() => this.phone.tool('phone_style', this.#look))
			.then(
				() => undefined,
				(error: Error) => this.note(`The font pack did not apply: ${error.message}`),
			);
	}

	/**
	 * Sets how good the phone's connection is.
	 * @param network `online`, `slow` or `offline`.
	 */
	connect(network: NetworkName) {
		this.choose({ set: 'network', network });
		this.cutWhenOffline();
	}

	/**
	 * Keeps the phone offline whatever its connection is set to.
	 * @param held Whether to keep it offline.
	 */
	hold(held: boolean) {
		this.choose({ set: 'held', held });
		this.cutWhenOffline();
	}

	private startsWith(conditions = this.#conditions.get()) {
		return askRules('phone_start', { conditions });
	}

	private isOffline(): boolean {
		return this.startsWith().network === 'offline';
	}

	private cutWhenOffline() {
		cutMedia(this.isOffline());
	}

	private choose(choice: Choice) {
		const conditions = this.#conditions.get();
		const chosen = askRules('phone_choose', { conditions, choice });

		this.#conditions.set(chosen.conditions);

		if (this.phone.on) {
			chosen.acts.forEach((act) => void this.enact(act));
		}

		if (chosen.restarts) {
			this.restartIfOn();
		}
	}

	private enact(act: Act): Promise<unknown> {
		return act.act === 'happen'
			? this.phone.happen(act.input)
			: this.phone.tool(act.name, act.input);
	}

	/**
	 * The addon requests the phone made since it started, as a HAR file.
	 * @returns The file's contents.
	 */
	async exportHar(): Promise<Blob> {
		const har = await this.phone.tool('phone_har', { kind: 'export' });

		return new Blob([JSON.stringify(har, null, 2)], { type: 'application/json' });
	}

	/**
	 * Lists the requests the addon made since the phone started.
	 * @returns The requests, newest first.
	 */
	async traffic(): Promise<Exchange[]> {
		return (await this.phone.tool('phone_har', { kind: 'list' })) as Exchange[];
	}

	/**
	 * Reads what a server answered.
	 * @param id The request's id.
	 * @returns The text, or null once the phone forgot it.
	 */
	async trafficBody(id: number): Promise<string | null> {
		return (await this.phone.tool('phone_har', { kind: 'body', id })) as string | null;
	}

	/** The answers the author wrote for this addon's requests. */
	get answers(): KeptAnswer[] {
		const changed = this.#answers.get();

		return changed?.plugin === this.#id ? changed.answers : answersFor(this.#id);
	}

	/**
	 * Gives the author's answers to every later request for their addresses, also after a restart.
	 * @param answers The answers, in place of those before.
	 */
	async answerWith(answers: KeptAnswer[]) {
		keepAnswers(this.#id, answers);
		this.#answers.set({ plugin: this.#id, answers });

		if (this.phone.on) {
			await this.phone.tool('phone_har', { kind: 'keep', answers });
		}
	}

	/**
	 * Answers addon requests from a HAR file instead of the network, from the next start on.
	 * @param file The HAR file, or null to use the network again.
	 * @returns How many recorded answers the phone will give.
	 */
	async replayHar(file: File | null): Promise<number> {
		const har = file ? (JSON.parse(await file.text()) as JsonValue) : null;

		this.#replay.set(har);
		await this.reload();

		return har ? countEntries(har) : 0;
	}

	/**
	 * Opens every screen the phone can show with the addon running, then returns to where it was.
	 * @returns Each screen's route, whether it opened, the errors the addon logged there and what was not simulated.
	 */
	async crawl(): Promise<CrawlReport> {
		return (await this.phone.tool('phone_crawl', { now: Date.now() })) as CrawlReport;
	}

	/**
	 * Checks every text on the shown screen against WCAG contrast, over the backdrop it is drawn on.
	 * @returns The text that is too faint to read.
	 */
	contrast(): Promise<ContrastFailure[]> {
		return this.phone.tool('phone_contrast', null);
	}

	/**
	 * Copies what the share sheet offered, as its Copy action does, and closes the sheet.
	 * @param text The shared text.
	 */
	copyShared(text: string) {
		this.#question.set(null);
		navigator.clipboard
			.writeText(text)
			.catch(() => this.note('The browser did not allow copying.'));
	}

	/**
	 * Saves a file the phone shares to the computer.
	 * @param name The file's name.
	 * @param data The file, in base64.
	 */
	saveShared(name: string, data: string) {
		this.#question.set(null);
		const bytes = Uint8Array.from(atob(data), (character) => character.charCodeAt(0));

		download(new Blob([bytes]), name);
	}

	/**
	 * Opens a notification: unlocks the phone and goes where the notification links.
	 * @param notification The notification.
	 */
	openNotification(notification: PostedNotification) {
		this.notifications.remove(notification.id);
		this.lockScreen(false);

		if (notification.link) {
			void this.phone.happen({ kind: 'open', route: notification.link });
		}
	}

	/**
	 * Answers a notification from its reply action, as the system's inline reply does.
	 * @param notification The notification.
	 * @param text What was typed.
	 */
	replyToNotification(notification: PostedNotification, text: string) {
		const reply = notification.reply;

		this.notifications.remove(notification.id);

		if (reply && this.phone.on) {
			void this.phone.tool('phone_complete', {
				kind: 'notificationReply',
				plugin: reply.plugin,
				channel: reply.channel,
				message: reply.message,
				text,
			});
		}
	}

	/**
	 * Locks or unlocks the phone; the app moves to the background while locked, as it does on a device.
	 * @param locked Whether the lock screen shows.
	 */
	lockScreen(locked: boolean) {
		this.cover(locked ? 'locked' : null);
	}

	/**
	 * Covers Discord with the lock screen, the notification shade or the home screen, or returns to it.
	 * The lock and home screens move the app to the background and back, as they do on a device.
	 * @param next The system screen, or null for Discord.
	 */
	cover(next: Cover) {
		const away = (cover: Cover) => cover === 'locked' || cover === 'home';
		const before = this.notifications.cover;

		if (before === next) {
			return;
		}

		this.notifications.show(next);

		if (this.phone.on && away(before) !== away(next)) {
			void this.phone.happen({
				kind: 'system',
				event: away(next) ? 'app.background' : 'app.foreground',
			});
		}
	}

	/**
	 * The roles the studio shows the server as, or null for the signed-in account's own.
	 * @returns The role ids.
	 */
	get viewingAs(): string[] | null {
		return this.#conditions.get().roles;
	}

	/**
	 * Shows the server as someone with only these roles would see it, as Discord's View Server As Role does.
	 * @param roles The role ids, or null for the account's own roles.
	 */
	viewAs(roles: string[] | null) {
		this.choose({ set: 'roles', roles });
	}

	/**
	 * Puts an app on the phone beside Discord, or takes it off, which decides where links open.
	 * @param name The app's name.
	 * @param on Whether the phone has it.
	 */
	installApp(name: string, on: boolean) {
		installApp(name, on);

		if (this.phone.on) {
			void this.phone.tool('phone_apps', { apps: appsOnPhone() });
		}
	}

	/**
	 * The seed of the chaos the phone runs under, or null when it runs calmly.
	 * @returns The seed.
	 */
	get chaos(): number | null {
		return this.#conditions.get().chaos;
	}

	/**
	 * Fails some addon requests and sends system events at random, the same way for the same seed.
	 * @param seed The seed, or null to stop.
	 */
	stir(seed: number | null) {
		this.choose({ set: 'chaos', seed });
	}

	/**
	 * Whether Discord often draws while addons are still running, and then without them.
	 * @returns Whether the phone is busy.
	 */
	get busy(): boolean {
		return this.#conditions.get().busy;
	}

	/**
	 * Has Discord draw without addons for a moment again and again, as on a phone with much to do.
	 * @param on Whether the phone is busy.
	 */
	occupy(on: boolean) {
		this.choose({ set: 'busy', on });
	}

	/**
	 * Whether Discord's servers can send notifications to the phone.
	 * @returns Whether it gets them.
	 */
	get push(): boolean {
		return this.#conditions.get().push;
	}

	/**
	 * Starts the phone again as one that gets Discord's push notifications, or as one that gets none.
	 * @param on Whether it gets them.
	 */
	allowPush(on: boolean) {
		this.choose({ set: 'push', on });
	}

	/**
	 * Whether the phone is signed in to its second account.
	 * @returns Whether the second account is in use.
	 */
	get secondAccount(): boolean {
		return this.#conditions.get().second;
	}

	/**
	 * Signs in to the phone's other account, which has its own friends, messages, settings and account storage.
	 * @param second Whether to use the second account.
	 */
	useSecondAccount(second: boolean) {
		this.choose({ set: 'second', second });
	}

	/**
	 * Whether the phone asks for less motion, as with Reduce Motion on an iPhone or animations off on Android.
	 * @returns Whether it does.
	 */
	get still(): boolean {
		return this.#conditions.get().still;
	}

	/**
	 * Has the phone ask for less motion, or stops it.
	 * @param still Whether it asks.
	 */
	reduceMotion(still: boolean) {
		setLessMotion(still);
		this.choose({ set: 'still', still });
	}

	/**
	 * The simulated members who chat on their own, or null when nobody does.
	 * @returns Their seed, pace and who writes their words.
	 */
	get crowd(): CrowdChoice | null {
		return this.#conditions.get().crowd;
	}

	/**
	 * Lets simulated members join, chat, reply and react, or stops them.
	 * @param crowd How they behave, or null to stop them. A model must have been started with `startLines`.
	 */
	gather(crowd: CrowdChoice | null) {
		if (!crowd?.model) {
			this.#lines?.stop();
			this.#lines = undefined;
		}

		this.choose({ set: 'crowd', crowd });
	}

	/**
	 * Starts the on-device model that writes the simulated members' messages.
	 * @param progress Hears how much of the model has downloaded, from 0 to 1.
	 */
	async startLines(progress: (loaded: number) => void) {
		this.#lines ??= await MemberLines.start(
			(request, text) => void this.phone.tool('phone_line', { request, text }),
			(problem) => this.note(`The on-device model could not write a message: ${problem}`),
			progress,
		);
	}

	/**
	 * The phone's latest vibration, which the studio shows as a shake.
	 * @returns When it started, how strong it is from 0 to 1, and how long it lasts.
	 */
	get buzz(): Buzz | null {
		return this.#buzz.get();
	}

	/**
	 * Whether addon requests are answered from a HAR file.
	 * @returns True while replaying.
	 */
	get replaying(): boolean {
		return this.#replay.get() !== null;
	}

	/**
	 * Gives the phone an older astral, which applies the next time it starts.
	 * @param version The addon API it has, or null for the newest.
	 */
	age(version: string | null) {
		this.choose({ set: 'api', api: version });
	}

	/**
	 * Opens one of astral's links on the phone.
	 * @param url The link.
	 */
	async openLink(url: string) {
		await this.phone
			.dev('POST', '/open', { link: url })
			.catch((error: Error) => this.note(error.message));
	}

	/**
	 * Sets the phone's language, which restarts it as iOS restarts apps.
	 * @param locale The locale.
	 */
	speak(locale: string) {
		this.choose({ set: 'locale', locale });
	}

	/**
	 * Chooses the phone's make, which applies the next time it starts.
	 * @param platform The platform it runs.
	 */
	become(platform: PhonePlatform) {
		this.choose({ set: 'platform', platform });
	}

	/**
	 * Gives the phone's screen another shape; it takes effect when the phone next starts.
	 * @param shape The shape.
	 */
	reshape(shape: ScreenShape) {
		this.choose({ set: 'shape', shape });
	}

	/**
	 * Puts one of Discord's app themes on the phone.
	 * @param theme The app theme.
	 * @param choice The gradient's id when a gradient is worn, or the app theme again.
	 */
	recolor(theme: string, choice: string) {
		this.choose({ set: 'theme', theme, choice });
	}

	/**
	 * Moves the phone to another time zone, which restarts it.
	 * @param zone The IANA zone name.
	 */
	travel(zone: string) {
		this.choose({ set: 'zone', zone });
	}

	/** Forgets everything the addon and astral stored on this phone, then starts it as new. */
	async erase() {
		const disk = this.#addon?.().disk;

		if (disk) {
			listenToMotion(0, () => undefined);
			stopVoice();
			this.#calls.close();
			this.phone.stop();
			await eraseDisk(disk);
		}

		await this.start();
	}

	/** @returns The data package the phone starts from, or null for the astral server. */
	get dataPackage(): DataPackage | null {
		return this.#dataPackage.get();
	}

	/**
	 * Starts the phone from a Discord data package, read in the browser: one of its servers, its DMs and friends.
	 * @param file The package's zip.
	 */
	async loadDataPackage(file: File) {
		this.#packageFiles = await readDataPackage(file);
		await this.choosePackageServer(null, file.name);
	}

	/**
	 * Picks which of the data package's servers the phone shows.
	 * @param server The server's id, or null for the one with the most messages.
	 * @param name The package's file name.
	 */
	async choosePackageServer(server: string | null, name = this.#dataPackage.get()?.name ?? '') {
		const files = this.#packageFiles;

		if (!files) {
			return;
		}

		const read = (await this.phone.tool('phone_data_package', {
			files,
			server,
		})) as PackageRead;
		this.#server = Promise.resolve(read.snapshot);
		this.#packageMe = read.snapshot.people.me ?? null;
		this.#dataPackage.set({
			name,
			server: read.server,
			servers: read.servers,
			channels: read.snapshot.channels.length,
		});
		this.restartIfOn();
	}

	/** Goes back to the astral server from the data package. */
	forgetDataPackage() {
		this.#packageFiles = undefined;
		this.#packageMe = null;
		this.#server = undefined;
		this.#dataPackage.set(null);
		this.restartIfOn();
	}

	/**
	 * Sets what the simulated Discord looks like when the phone starts.
	 * @param scene The scene's name, or an empty string for the usual one.
	 */
	setScene(scene: string) {
		this.choose({ set: 'scene', scene });
	}

	get scene() {
		return this.#conditions.get().scene;
	}

	/**
	 * Shows a captured screen from a file.
	 * @param bytes The capture.
	 */
	async openCapture(bytes: Uint8Array) {
		this.#capture = bytes;
		await this.start();
		await this.phone.happen({ kind: 'capture', cut: LAST_BATCH });
	}

	/** Turns the phone on, or off and on again. */
	start(): Promise<void> {
		if (this.#starting) {
			this.#again = true;

			return this.#starting;
		}

		this.#starting = this.boot().finally(() => {
			this.#starting = undefined;

			if (this.#again) {
				this.#again = false;
				void this.start();
			}
		});

		return this.#starting;
	}

	/**
	 * Starts the phone as new, with an empty storage and no connection to a real server, and runs a test on it. The
	 * phone stays on afterwards, showing where the test ended.
	 * @param file The test's path, for its messages.
	 * @param source The test.
	 * @param listener Receives how far the test got.
	 */
	async testOnPhone(file: string, source: string, listener: (news: PhoneTestNews) => void) {
		const addon = this.#addon?.().id;

		if (!addon) {
			throw new Error('There is no addon to test.');
		}

		await this.#starting?.catch(() => undefined);
		this.#testing = undefined;
		this.#starting = this.boot(true).finally(() => {
			this.#starting = undefined;
		});
		await this.#starting;
		this.#testing = listener;
		await this.phone.tool('phone_addon_test', { command: 'begin', addon, file, source });
	}

	/** Ends the running test; the phone stays on. */
	async stopTest() {
		this.#testing = undefined;
		await this.phone.tool('phone_addon_test', { command: 'stop' });
	}

	/**
	 * Runs a phone test on a second phone that nobody sees.
	 * @param addon The addon to put on it.
	 * @param file The test file's path.
	 * @param source The test.
	 * @returns Why it failed, or nothing when it passed.
	 */
	async testUnseen(addon: PhoneAddon, file: string, source: string): Promise<string | undefined> {
		const phone = new SimulatedPhone();

		try {
			await phone.start({
				files: phoneFiles(addon),
				setup: { ...this.setup(null), scene: null },
				style: this.#look,
				session: null,
				isolated: true,
			});

			return await new Promise<string | undefined>((resolve, reject) => {
				phone.onEffect((effect) => {
					if (effect.kind !== 'addonTest') {
						return;
					}

					const { progress } = effect as unknown as PhoneTestNews;

					if (progress.state === 'passed') {
						resolve(undefined);
					} else if (progress.state === 'failed') {
						resolve(progress.message);
					}
				});
				phone
					.tool('phone_addon_test', { command: 'begin', addon: addon.id, file, source })
					.catch(reject);
			});
		} finally {
			phone.stop();
		}
	}

	private endTest(message: string) {
		const listener = this.#testing;

		this.#testing = undefined;
		listener?.({ steps: [], progress: { state: 'failed', line: 0, message } });
	}

	/** Loads the addon as it is now into the running phone, as pushing it to a device does. */
	async reload() {
		const addon = this.#addon?.();

		if (!addon) {
			return;
		}

		if (!this.phone.on) {
			await this.start();

			return;
		}

		this.#notes.set([]);
		this.#unsupported.set([]);
		this.#unusedPermissions.set([]);
		this.notifications.clear();
		this.#id = addon.id;
		this.#playing += 1;

		try {
			await this.readActivity({ clear: true });

			const { status, body } = await this.phone.dev('PUT', '/plugin', {
				manifest: addon.manifest,
				main: addon.main,
				modules: addon.modules,
				assets: pushedMedia(addon.media),
			});
			const reply = body as PushReply;

			this.fail(
				status === 200 && reply.running
					? null
					: (reply.error ?? 'The addon did not start.'),
			);
		} catch (error) {
			this.fail((error as Error).message);
		}
	}

	/**
	 * Answers what the phone asked.
	 * @param answer The answer's fields, or null when it was dismissed.
	 */
	answer(answer: JsonObject | null) {
		const asked = this.question;

		this.#question.set(null);

		const told = asked && askRules('phone_answer', { question: asked, answer });

		if (told) {
			void this.phone.tool('phone_complete', told).catch(() => undefined);
		}
	}

	/**
	 * Lets a plugin end the recording on screen.
	 * @param stop Ends the recording with this request, or null once it is over.
	 */
	onStopRecording(stop: ((request: number) => void) | null) {
		this.#stopRecording = stop;
	}

	private dropCapture(request: number) {
		const asked = this.question;

		if ((asked?.kind === 'camera' || asked?.kind === 'recorder') && asked.request === request) {
			this.#question.set(null);
		}
	}

	/**
	 * Answers a file question with a picked file.
	 * @param file The file.
	 */
	async answerFile(file: File) {
		this.answer({ name: file.name, data: await encoded(file) });
	}

	private restartIfOn() {
		if (this.phone.on || this.#starting) {
			void this.start().catch(() => undefined);
		}
	}

	/**
	 * Turns on a second phone like this one, unseen and in a small server, to try things on. Its simulated Discord
	 * answers, and nothing it does opens a real connection.
	 * @param unlike What to choose differently on it, such as its language.
	 * @returns The phone and the id of the addon on it. Stop the phone when done.
	 */
	async spare(unlike: Choice[] = []): Promise<{ phone: SimulatedPhone; plugin: string }> {
		const addon = this.#addon?.();

		if (!addon) {
			throw new Error('There is no addon to try.');
		}

		const phone = new SimulatedPhone();
		const conditions = unlike.reduce(
			(chosen, choice) => askRules('phone_choose', { conditions: chosen, choice }).conditions,
			this.#conditions.get(),
		);

		await phone.start({
			files: phoneFiles(addon),
			setup: { ...this.setup(null, conditions), scene: null },
			style: this.#look,
			session: null,
			isolated: true,
		});

		return { phone, plugin: addon.id };
	}

	/**
	 * Lists the functions a plugin's source gives to astral.
	 * @param source The source.
	 * @returns The callbacks, in the order they are written.
	 */
	async callbacks(source: string): Promise<Callback[]> {
		return (await this.phone.tool('phone_silence', {
			command: 'callbacks',
			source,
		})) as Callback[];
	}

	/**
	 * Lists the named functions of a Lua file.
	 * @param source The file's text.
	 * @returns The functions, in the order they are written.
	 */
	async functionsOf(source: string): Promise<LuaPins.Function[]> {
		return (await this.phone.tool('phone_pin', {
			command: 'functions',
			source,
		})) as LuaPins.Function[];
	}

	/**
	 * Has the phone copy what a function is called with the next time.
	 * @param wanted The function.
	 * @param source The text of its file now, where it may have moved.
	 */
	async waitForCall(wanted: PinTarget, source: string) {
		const functions = await this.functionsOf(source);
		const target =
			functions.find(({ name, which }) => name === wanted.name && which === wanted.which) ??
			wanted;

		await this.phone.tool('phone_pin', {
			command: 'wait',
			chunk: chunkOf(this.addonId, wanted.path),
			line: target.line,
			parameters: target.parameters,
		});
	}

	/** @returns The call that was waited for, once it came. */
	async caughtCall(): Promise<CaughtCall> {
		return (await this.phone.tool('phone_pin', { command: 'caught' })) as CaughtCall;
	}

	/** Stops waiting for a call. */
	async forgetCall() {
		await this.phone.tool('phone_pin', { command: 'forget' });
	}

	/**
	 * Loads the addon on a second, unseen phone and calls only the pinned function there.
	 * @param pin The pinned call.
	 * @returns What came of it.
	 */
	async makeCall(pin: Pin): Promise<Made> {
		return (await this.withPinned(pin, 'make')) as Made;
	}

	/**
	 * Writes a pinned call as a test, without private values.
	 * @param pin The pinned call.
	 * @returns The test's text.
	 */
	async testOfCall(pin: Pin): Promise<string> {
		return (await this.withPinned(pin, 'test')) as string;
	}

	private async withPinned(pin: Pin, command: 'make' | 'test'): Promise<unknown> {
		const { phone, plugin } = await this.spare();

		try {
			return await phone.tool('phone_pin', {
				command,
				pinned: {
					plugin,
					target: {
						chunk: chunkOf(plugin, pin.target.path),
						name: pin.target.name,
						which: pin.target.which,
					},
					arguments: pin.call.arguments,
					is_shared: false,
				},
			});
		} finally {
			phone.stop();
		}
	}

	/**
	 * Does everything up to a moment again on a second, unseen phone and asks how far a callback got.
	 * @param callback The callback.
	 * @param moment The moment.
	 * @returns The explanation, and what the second phone could not do again.
	 */
	async whySilent(callback: Callback, moment: number): Promise<Explained> {
		const { reply, missed } = await this.repeat(moment, (plugin, replay) => ({
			command: 'explain',
			question: { plugin, at: callback.at, call: callback.call, ...replay },
		}));

		return { silence: reply as Silence, missed };
	}

	/**
	 * Does everything up to a moment again on a second, unseen phone and follows it through the addon's main.lua.
	 * @param moment The moment.
	 * @returns What ran, and what the second phone could not do again.
	 */
	async wayOf(moment: number): Promise<{ walk: Walk; missed: string[] }> {
		const { reply, missed } = await this.repeat(moment, (plugin, replay) => ({
			command: 'walk',
			way: { plugin, ...replay },
		}));

		return { walk: reply as Walk, missed };
	}

	private async repeat(
		moment: number,
		question: (plugin: string, replay: Replay) => SilenceCommand,
	): Promise<{ reply: unknown; missed: string[] }> {
		const addon = this.#addon?.();

		if (!addon) {
			throw new Error('There is no addon to ask about.');
		}

		const replay = (await this.phone
			.tool('phone_silence', { command: 'leading', moment })
			.catch((error: Error) => {
				throw new Error(`The studio can't ${error.message} again on a second phone.`);
			})) as Replay;
		const phone = new SimulatedPhone();

		await this.phone.save();

		try {
			await phone.start({
				files: phoneFiles(addon),
				setup: this.setup((await this.#server) ?? null),
				style: this.#look,
				opened: this.#capture,
				disk: addon.disk,
				standsIn: true,
				session: null,
			});

			return {
				reply: await phone.tool('phone_silence', question(addon.id, replay)),
				missed: replay.missed,
			};
		} finally {
			phone.stop();
		}
	}

	private freshStart(addon: PhoneAddon | undefined): PhoneStart {
		return {
			files: phoneFiles(addon),
			setup: { ...this.setup(null), me: null, scene: 'usual' },
			style: this.#look,
			session: null,
			isolated: true,
		};
	}

	private usualStart(addon: PhoneAddon | undefined, server: JsonObject | null): PhoneStart {
		return {
			files: phoneFiles(addon),
			setup: {
				...this.setup(server),
				watch: this.values.wanted && addon ? addon.id : null,
				follow_text: true,
			},
			style: this.#look,
			opened: this.#capture,
			disk: addon?.disk,
			session: this.#session,
			network: this.startsWith().network,
			har: this.#replay.get() ?? undefined,
			answers: addon ? answersFor(addon.id) : undefined,
			chaos: this.chaos ?? undefined,
		};
	}

	private setup(server: JsonObject | null, conditions = this.#conditions.get()): JsonObject {
		const { zone, platform, shape } = conditions;
		const { scene, api, device } = this.startsWith(conditions);

		return {
			version: released.trim(),
			server,
			me: this.#packageMe ?? (this.#profile as JsonObject | null),
			scene,
			api,
			zone: localZone(zone),
			device: { ...device, ...screenOf(displaySize(platform, shape)), apps: appsOnPhone() },
		};
	}

	private async boot(isFresh = false) {
		const addon = this.#addon?.();

		this.endTest('The phone was started again.');
		this.#id = addon?.id ?? '';
		this.#playing += 1;
		this.#activity.set(NO_ACTIVITY);
		this.#server ??= mirroredServer();
		this.fail(null);
		this.#question.set(null);
		this.#notes.set([]);
		this.#unsupported.set([]);
		this.#unusedPermissions.set([]);
		this.notifications.clear();
		this.values.clear();

		const server = await this.#server;

		if (!server) {
			this.#server = undefined;
		}

		stopVoice();
		this.#calls.close();
		await this.phone.start(isFresh ? this.freshStart(addon) : this.usualStart(addon, server));

		if (!isFresh) {
			for (const act of this.startsWith().acts) {
				await this.enact(act);
			}
		}

		if (this.#font.family) {
			await this.applyFont();
		}

		if (this.#buildPalette !== null) {
			await this.applyBuildPalette();
		}

		if (addon) {
			await this.check(addon.id);
		}

		clearTimeout(this.#watching);
		this.watchActivity();
	}

	private inMainFile(text: string): string {
		return text.replaceAll(`${this.#id}:`, MAIN_FILE);
	}

	private fail(failure: string | null) {
		const problem = failure === null ? null : this.inMainFile(failure);

		if (problem !== this.#problem.get()) {
			this.#problem.set(problem);
			this.#problemChanged?.();
		}
	}

	private watchActivity() {
		this.#watching = setTimeout(() => {
			const read = document.hidden ? Promise.resolve() : this.readActivity();

			void read
				.catch(() => undefined)
				.finally(() => {
					if (this.phone.on) {
						this.watchActivity();
					}
				});
		}, ACTIVITY_POLL_MS);
	}

	private async readActivity(request: JsonObject = {}) {
		if (this.values.wanted) {
			await this.values.read();
		}

		const known = this.#activity.get();
		const { body } = await this.phone.dev('POST', '/activity', {
			...request,
			seen: known.revision,
		});
		const next = { ...known, ...(body as Partial<Activity>) };

		if (JSON.stringify(next) === JSON.stringify(known)) {
			return;
		}

		this.#activity.set(next);

		if (next.entries !== known.entries) {
			this.#activityChanged?.(next.entries);
		}
	}

	private async check(id: string) {
		const { body } = await this.phone.dev('GET', '/status');
		const plugins = ((body as JsonObject).plugins ?? []) as {
			id: string;
			running: boolean;
			error?: string;
		}[];
		const plugin = plugins.find((candidate) => candidate.id === id);

		this.fail(!plugin || plugin.running ? null : (plugin.error ?? 'The addon did not start.'));
	}

	private doubt(name: string) {
		const doubted = this.#unsupported.get();

		if (!doubted.includes(name)) {
			this.#unsupported.set([...doubted, name]);
		}
	}

	private note(text: string, source?: number) {
		const notes = this.#notes.get();

		this.#notes.set(
			[...notes, { id: (notes.at(-1)?.id ?? 0) + 1, text, source }].slice(-MAX_NOTES),
		);
	}

	private logged(line: string) {
		const id = this.#id;

		if (belongsTo(line, id)) {
			this.note(
				line.startsWith(`${id}: `) ? line.slice(id.length + 2) : this.inMainFile(line),
				sourceLine(line, id),
			);
		}
	}

	private vibrate(intensity: number, duration: number) {
		this.#buzz.set({ at: performance.now(), intensity, duration });

		if (matchMedia('(pointer: coarse)').matches) {
			navigator.vibrate?.(duration);
		}
	}

	private playPattern(events: JsonValue | undefined) {
		for (const event of Array.isArray(events) ? events : []) {
			const { time, intensity, duration } = event as Record<string, number>;

			setTimeout(() => this.vibrate(intensity, duration), time);
		}
	}

	private hearVoice({ url, at, speed }: PhoneEffect) {
		if (typeof url !== 'string') {
			stopVoice();

			return;
		}

		void playVoice(url, { at: Number(at), speed: Number(speed) }).catch((error: Error) => {
			if (error.name !== 'AbortError') {
				this.note('The browser did not play a voice message.');
			}
		});
	}

	private play(path: string, volume: number, owner: string, id: number) {
		if (!mayLoad(path)) {
			this.note('The phone is offline, so a sound did not load.');

			return;
		}

		const audio = new Audio(phoneFile(path) ?? path);

		audio.volume = Math.min(1, Math.max(0, volume));
		void this.#sounds
			.play(owner, id, audio)
			.catch(() => this.note('The browser did not play a sound.'));
	}

	private perform(effect: PhoneEffect) {
		const text = (name: string) => String(effect[name] ?? '');

		switch (effect.kind) {
			case 'buzz':
				this.playPattern(effect.events);
				break;
			case 'question':
				this.#question.set(effect.question as PhoneQuestion);
				break;
			case 'note':
				this.note(text('text'));

				if (typeof effect.doubted === 'string') {
					this.doubt(effect.doubted);
				}
				break;
			case 'clipboard':
				navigator.clipboard
					.writeText(text('text'))
					.catch(() => this.note('The browser did not allow copying.'));
				break;
			case 'open':
				if (effect.web === true && this.isOffline()) {
					this.note('The phone is offline, so a web page did not open.');

					break;
				}

				if (effect.web === true) {
					window.open(text('url'), '_blank', 'noopener');
				}

				this.note(text('note'));
				break;
			case 'sound':
				this.play(text('path'), Number(effect.volume), text('owner'), Number(effect.sound));
				break;
			case 'stopAudio':
				this.#sounds.stop(
					text('owner'),
					typeof effect.sound === 'number' ? effect.sound : undefined,
				);
				break;
			case 'call':
				this.#calls.hear(effect as unknown as CallState);
				break;
			case 'callSound':
				this.#calls.play(text('name'));
				break;
			case 'voice':
				this.hearVoice(effect);
				break;
			case 'motion':
				listenToMotion(Number(effect.rate) || 0, (reading) => {
					void this.phone
						.tool('phone_complete', { kind: 'motion', ...reading })
						.catch(() => listenToMotion(0, () => undefined));
				});
				break;
			case 'stopRecording':
				this.#stopRecording?.(Number(effect.request));
				break;
			case 'cancelCapture':
				this.dropCapture(Number(effect.request));
				break;
			case 'speak':
				this.#sounds.speak(text('owner'), Number(effect.sound), text('text'));
				break;
			case 'line':
				this.#lines?.ask(effect as unknown as LineRequest);
				break;
			case 'log':
				this.logged(text('line'));
				break;
			case 'image':
				addGeneratedImage(text('name'), pngUrl(text('png')));
				break;
			case 'unusedPermissions':
				this.#unusedPermissions.set(unusedBy(effect.plugins, this.#id));
				break;
			case 'theme':
				this.#themeChosen?.(text('theme'));
				break;
			case 'dismissNotifications':
				this.notifications.dismiss(effect.dismissal);
				break;
			case 'addonTest': {
				const news = effect as unknown as PhoneTestNews;

				this.#testing?.(news);

				if (news.progress.state !== 'running') {
					this.#testing = undefined;
				}
				break;
			}
			case 'notification':
				this.notifications.schedule(effect.notice, Number(effect.delay) || 0);
		}
	}
}
