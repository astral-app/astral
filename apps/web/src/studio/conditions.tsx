import { Popover, PopoverContent, PopoverTrigger } from '@ui-sdk/solid/popover';
import { For, Show, createMemo, createSignal } from 'solid-js';

import type { NetworkMode, Session } from './session';

import { Switch } from '~/ui';
import { DISCORD_LOCALES } from './discord-strings/locales';
import { DEFAULT_LOCALE, setDiscordLocale } from './discord-strings/strings';
import { DISCORD_ZONES, phoneZone, setPhoneZone } from './discord-data/zones';

const NETWORKS: { value: NetworkMode; label: string }[] = [
	{ value: 'online', label: 'Online' },
	{ value: 'slow', label: 'Slow' },
	{ value: 'offline', label: 'Offline' },
];
const SYSTEM_EVENTS = [
	{ event: 'app.memory_warning', label: 'Low memory' },
	{ event: 'app.screenshot', label: 'Screenshot' },
	{ event: 'app.background', label: 'Background' },
	{ event: 'app.foreground', label: 'Foreground' },
];

/**
 * What the phone runs under: language, time zone, connection, astral's version, permissions and system events.
 * @param props The session, and whether an addon runs whose permissions can be denied.
 * @returns The button and its popover.
 */
export function Conditions(props: { session: Session; plugin: boolean }) {
	const [open, setOpen] = createSignal(false);
	const permissions = createMemo(() => props.session.permissionsOf(props.session.source));
	const changed = createMemo(
		() =>
			Number(props.session.network !== 'online') +
			Number(props.session.olderApi !== '') +
			props.session.denied.length,
	);

	function grant(permission: string, granted: boolean) {
		const others = props.session.denied.filter((name) => name !== permission);

		props.session.denied = granted ? others : [...others, permission];
		props.session.reset();
	}

	function openMarketplace() {
		setOpen(false);
		void props.session.control.openLink('astral://settings/marketplace');
	}

	return (
		<Popover open={open()} onOpenChange={setOpen}>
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
