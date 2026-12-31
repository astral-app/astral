import { Popover, PopoverContent, PopoverTrigger } from '@ui-sdk/solid/popover';
import { SHAPES } from './phone-size';
import { For, Show, createMemo, createSignal } from 'solid-js';
import { NETWORK_LABELS } from './engine/network-profiles';
import { SweepDialog } from './sim/sweep-dialog';
import {
	STEEPEST_PITCH,
	STEEPEST_ROLL,
	UPRIGHT,
	motionRate,
	setTilt,
	shake,
	tilt,
	turn,
} from './sim/tilt';
import { TEXT_SIZES, setTextScale, textScale } from './sim/text-scale';
import { COLOUR_VISIONS, colourVision, setColourVision } from './sim/colour-vision';

import type { NetworkMode, Session } from './session';

import { Switch } from '~/ui';
import { DISCORD_LOCALES } from './discord-strings/locales';
import { DEFAULT_LOCALE, setDiscordLocale } from './discord-strings/strings';
import { buildLabel, chooseDiscordBuild, chosenBuild, discordBuilds } from './discord-builds';
import discordBuild from './discord-build.toml';
import { DISCORD_ZONES, phoneZone, setPhoneZone } from './discord-data/zones';
import { download } from './export';
import { screenDirection, setRightToLeft } from './sim/direction';
import { movePhoneClock, phoneClock, phoneNow } from './sim/phone-clock';
import { PHONE_APPS, installedApps } from './sim/phone-apps';
import { SEED_RANGE } from './world-seed';

const NETWORKS: { value: NetworkMode; label: string }[] = Object.entries(NETWORK_LABELS).map(
	([value, label]) => ({ value: value as NetworkMode, label }),
);
const MINUTE_MS = 60_000;
const HOUR_MS = 3_600_000;
const DAY_MS = 86_400_000;
const SKIPS = [
	{ label: '+1 min', ms: MINUTE_MS },
	{ label: '+1 h', ms: HOUR_MS },
	{ label: '+1 day', ms: DAY_MS },
];
const SYSTEM_EVENTS = [
	{ event: 'app.memory_warning', label: 'Low memory' },
	{ event: 'app.screenshot', label: 'Screenshot' },
	{ event: 'app.background', label: 'Background' },
	{ event: 'app.foreground', label: 'Foreground' },
	{ event: 'gateway.invalid_session', label: 'Invalid session' },
	{ event: 'gateway.invalid_session.resumable', label: 'Resumable invalid session' },
	{ event: 'gateway.reconnect', label: 'Gateway reconnect' },
];

function localInput(ms: number): string {
	const date = new Date(ms);
	const pad = (value: number) => String(value).padStart(2, '0');

	return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/**
 * What the phone runs under: language, time zone, connection, astral's version, permissions and system events.
 * @param props The session, and whether an addon runs whose permissions can be denied.
 * @returns The button and its popover.
 */
export function Conditions(props: { session: Session; plugin: boolean }) {
	const [open, setOpen] = createSignal(false);
	const [roles, setRoles] = createSignal<{ id: string; name: string }[]>([]);
	const [sweepOpen, setSweepOpen] = createSignal(false);

	function opened(next: boolean) {
		setOpen(next);

		if (next && props.session.control.phone.on) {
			void props.session.control
				.world()
				.then((facts) => setRoles(facts.roles ?? []))
				.catch(() => setRoles([]));
		}
	}
	const permissions = createMemo(() => props.session.permissionsOf(props.session.code));
	const changed = createMemo(
		() =>
			Number(phoneClock().offset + phoneClock().skipped !== 0) +
			Number(props.session.network !== 'online') +
			Number(screenDirection() === 'rtl') +
			Number(textScale() !== 1) +
			Number(colourVision() !== '') +
			Number(props.session.control.chaos !== null) +
			Number(props.session.control.busy) +
			Number(!props.session.control.push) +
			Number(props.session.control.secondAccount) +
			Number(props.session.control.still) +
			Number(props.session.control.viewingAs !== null) +
			Number(props.session.shape !== 'portrait') +
			Number(props.session.olderApi !== '') +
			Number(chosenBuild() !== '') +
			installedApps().length +
			props.session.denied.length,
	);

	function grant(permission: string, granted: boolean) {
		const others = props.session.denied.filter((name) => name !== permission);

		props.session.denied = granted ? others : [...others, permission];
		props.session.reset();
	}

	function moveClock(offset: number, skipped: number) {
		const next = movePhoneClock(offset, skipped);

		props.session.control.phone.setClock(next.offset, next.skipped);
	}

	function setTime(local: string) {
		const wanted = new Date(local).getTime();

		if (Number.isNaN(wanted)) {
			return;
		}

		const { offset, skipped } = phoneClock();

		moveClock(offset + wanted - phoneNow(), skipped);
	}

	async function pickBuild(id: string) {
		try {
			props.session.control.useBuildPalette(await chooseDiscordBuild(id));
		} catch (error) {
			console.error(`Failed to switch the phone to Discord build ${id}:`, error);
		}
	}

	let harInput: HTMLInputElement | undefined;

	async function saveHar() {
		download(await props.session.control.exportHar(), 'phone.har');
	}

	async function pickHar(event: Event & { currentTarget: HTMLInputElement }) {
		const file = event.currentTarget.files?.[0];

		event.currentTarget.value = '';

		if (file) {
			await props.session.control.replayHar(file);
		}
	}

	function openMarketplace() {
		setOpen(false);
		void props.session.control.openLink('astral://settings/marketplace');
	}

	return (
		<Popover open={open()} onOpenChange={opened}>
			<PopoverTrigger class='pg-input conditions-trigger' aria-label='Phone conditions'>
				Conditions
				<Show when={changed() > 0}>
					<span class='pg-count'>{changed()}</span>
				</Show>
			</PopoverTrigger>
			<PopoverContent class='conditions' side='bottom' align='center' sideOffset={8}>
				<label class='conditions-row'>
					Language
					<select
						class='pg-input'
						value={props.session.locale}
						onChange={(event) => {
							const next = event.currentTarget.value;

							props.session.locale = next;
							void setDiscordLocale(next);
						}}
					>
						<option value={DEFAULT_LOCALE}>{DEFAULT_LOCALE}</option>
						<For each={DISCORD_LOCALES}>
							{(locale) => <option value={locale}>{locale}</option>}
						</For>
					</select>
				</label>
				<label class='conditions-row'>
					Discord build
					<select
						class='pg-input'
						value={chosenBuild()}
						onChange={(event) => void pickBuild(event.currentTarget.value)}
					>
						<option value=''>
							iOS {discordBuild.ios.version} ({discordBuild.ios.build}), as captured
						</option>
						<For each={discordBuilds}>
							{(build) => (
								<option value={build.id}>{buildLabel(build)} colours</option>
							)}
						</For>
					</select>
				</label>
				<label class='conditions-row'>
					Text size
					<select
						class='pg-input'
						value={String(textScale())}
						onChange={(event) => setTextScale(Number(event.currentTarget.value) || 1)}
					>
						<For each={TEXT_SIZES}>
							{(size) => (
								<option value={String(size.scale)}>
									{size.label} ({Math.round(size.scale * 100)}%)
								</option>
							)}
						</For>
					</select>
				</label>
				<label class='conditions-row'>
					Colour vision
					<select
						class='pg-input'
						value={colourVision()}
						onChange={(event) =>
							setColourVision(
								COLOUR_VISIONS.find(({ id }) => id === event.currentTarget.value)
									?.id ?? '',
							)
						}
					>
						<option value=''>Normal</option>
						<For each={COLOUR_VISIONS}>
							{(kind) => (
								<option value={kind.id} title={kind.id}>
									{kind.label}
								</option>
							)}
						</For>
					</select>
				</label>
				<button
					type='button'
					data-variant='secondary'
					data-size='sm'
					title='Shows this screen in long languages, right to left and at large text sizes'
					onClick={() => setSweepOpen(true)}
				>
					Sweep languages and sizes
				</button>
				<SweepDialog
					session={props.session}
					open={sweepOpen()}
					onOpenChange={setSweepOpen}
				/>
				<label class='conditions-row'>
					Time zone
					<select
						class='pg-input'
						value={phoneZone()}
						onChange={(event) => {
							setPhoneZone(event.currentTarget.value);
							props.session.control.travel(event.currentTarget.value);
						}}
					>
						<For each={DISCORD_ZONES}>
							{(zone) => <option value={zone}>{zone}</option>}
						</For>
					</select>
				</label>
				<label class='conditions-row'>
					Clock
					<input
						class='pg-input'
						type='datetime-local'
						value={localInput(phoneNow())}
						onChange={(event) => setTime(event.currentTarget.value)}
					/>
				</label>
				<div class='conditions-events'>
					<For each={SKIPS}>
						{(skip) => (
							<button
								type='button'
								data-variant='secondary'
								data-size='sm'
								title='Moves the clock ahead; timers that fall due fire'
								onClick={() =>
									moveClock(phoneClock().offset, phoneClock().skipped + skip.ms)
								}
							>
								{skip.label}
							</button>
						)}
					</For>
					<button
						type='button'
						data-variant='secondary'
						data-size='sm'
						title='Shows the real time again; skipped timers stay fired'
						onClick={() => moveClock(-phoneClock().skipped, phoneClock().skipped)}
					>
						Now
					</button>
				</div>
				<Show when={roles().length > 0}>
					<label class='conditions-row'>
						View as
						<select
							class='pg-input'
							value={props.session.control.viewingAs?.[0] ?? ''}
							onChange={(event) => {
								const role = event.currentTarget.value;

								props.session.control.viewAs(role ? [role] : null);
							}}
						>
							<option value=''>Your own roles</option>
							<For each={roles()}>
								{(role) => <option value={role.id}>{role.name}</option>}
							</For>
						</select>
					</label>
				</Show>
				<Switch
					label='Right to left'
					checked={screenDirection() === 'rtl'}
					onCheckedChange={setRightToLeft}
				/>
				<Switch
					label={
						props.session.control.chaos === null
							? 'Chaos'
							: `Chaos, seed ${props.session.control.chaos}`
					}
					checked={props.session.control.chaos !== null}
					onCheckedChange={(on) =>
						props.session.control.stir(
							on ? Math.floor(Math.random() * SEED_RANGE) : null,
						)
					}
				/>
				<Switch
					label='Second account'
					checked={props.session.control.secondAccount}
					onCheckedChange={(on) => props.session.control.useSecondAccount(on)}
				/>
				<Switch
					label='Busy phone'
					checked={props.session.control.busy}
					onCheckedChange={(on) => props.session.control.occupy(on)}
				/>
				<Switch
					label={
						props.session.platform === 'android' ? 'Animations off' : 'Reduce Motion'
					}
					checked={props.session.control.still}
					onCheckedChange={(still) => props.session.control.reduceMotion(still)}
				/>
				<Switch
					label="Discord's push notifications"
					checked={props.session.control.push}
					onCheckedChange={(on) => props.session.control.allowPush(on)}
				/>
				<Switch
					label='Locked'
					checked={props.session.control.notifications.locked}
					onCheckedChange={(locked) => props.session.control.lockScreen(locked)}
				/>
				<label class='conditions-row'>
					Screen
					<select
						class='pg-input'
						value={props.session.shape}
						onChange={(event) => {
							const next = event.currentTarget.value;
							const found = SHAPES[props.session.platform].find(
								(entry) => entry.shape === next,
							);

							props.session.shape = found?.shape ?? 'portrait';
						}}
					>
						<For each={SHAPES[props.session.platform]}>
							{(entry) => <option value={entry.shape}>{entry.label}</option>}
						</For>
					</select>
				</label>
				<fieldset class='conditions-apps'>
					<legend>Apps on the phone</legend>
					<For each={PHONE_APPS}>
						{(app) => (
							<label title={app.opens.join(', ')}>
								<input
									type='checkbox'
									checked={installedApps().includes(app.name)}
									onChange={(event) =>
										props.session.control.installApp(
											app.name,
											event.currentTarget.checked,
										)
									}
								/>
								{app.name}
							</label>
						)}
					</For>
				</fieldset>
				<Show when={motionRate() > 0}>
					<label class='conditions-row'>
						Tilt back and forth
						<input
							type='range'
							min={-STEEPEST_PITCH}
							max={STEEPEST_PITCH}
							value={tilt().pitch}
							onInput={(event) => turn({ pitch: event.currentTarget.valueAsNumber })}
						/>
					</label>
					<label class='conditions-row'>
						Tilt left and right
						<input
							type='range'
							min={-STEEPEST_ROLL}
							max={STEEPEST_ROLL}
							value={tilt().roll}
							onInput={(event) => turn({ roll: event.currentTarget.valueAsNumber })}
						/>
					</label>
					<div class='conditions-events'>
						<button
							type='button'
							data-variant='secondary'
							data-size='sm'
							onClick={shake}
						>
							Shake
						</button>
						<button
							type='button'
							data-variant='secondary'
							data-size='sm'
							onClick={() => setTilt(UPRIGHT)}
						>
							Hold upright
						</button>
					</div>
				</Show>
				<label class='conditions-row'>
					Network
					<select
						class='pg-input'
						value={props.session.network}
						onChange={(event) => {
							const next = event.currentTarget.value;

							props.session.network =
								NETWORKS.find((mode) => mode.value === next)?.value ?? 'online';
						}}
					>
						<For each={NETWORKS}>
							{(mode) => <option value={mode.value}>{mode.label}</option>}
						</For>
					</select>
				</label>
				<div class='conditions-events'>
					<button
						type='button'
						data-variant='secondary'
						data-size='sm'
						title="Saves the addon's requests since the phone started"
						onClick={() => void saveHar()}
					>
						Save HAR
					</button>
					<input
						ref={(element) => (harInput = element)}
						type='file'
						accept='.har,application/json'
						hidden
						onChange={(event) => void pickHar(event)}
					/>
					<Show
						when={props.session.control.replaying}
						fallback={
							<button
								type='button'
								data-variant='secondary'
								data-size='sm'
								title='Answers matching requests from a HAR file instead of the network'
								onClick={() => harInput?.click()}
							>
								Replay HAR
							</button>
						}
					>
						<button
							type='button'
							data-variant='secondary'
							data-size='sm'
							onClick={() => void props.session.control.replayHar(null)}
						>
							Stop replay
						</button>
					</Show>
				</div>
				<Show when={props.plugin}>
					<label class='conditions-row'>
						astral's addon API
						<select
							class='pg-input'
							value={props.session.olderApi}
							onChange={(event) => {
								props.session.olderApi = event.currentTarget.value;
								props.session.reset();
							}}
						>
							<option value=''>{props.session.apiVersion()}, the newest</option>
							<For each={props.session.olderApis()}>
								{(version) => <option value={version}>{version}</option>}
							</For>
						</select>
					</label>
					<div class='conditions-row'>
						Other addons
						<button
							type='button'
							data-variant='secondary'
							data-size='sm'
							onClick={openMarketplace}
						>
							Open the marketplace
						</button>
					</div>
					<div class='conditions-events'>
						<For each={SYSTEM_EVENTS}>
							{({ event, label }) => (
								<button
									type='button'
									data-variant='secondary'
									data-size='sm'
									title={`Sends ${event}`}
									onClick={() =>
										void props.session.control.phone.happen({
											kind: 'system',
											event,
										})
									}
								>
									{label}
								</button>
							)}
						</For>
					</div>
					<For each={permissions()}>
						{(permission) => (
							<Switch
								label={permission}
								checked={!props.session.denied.includes(permission)}
								onCheckedChange={(granted) => grant(permission, granted)}
							/>
						)}
					</For>
				</Show>
			</PopoverContent>
		</Popover>
	);
}
