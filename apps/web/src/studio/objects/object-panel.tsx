import {
	For,
	Match,
	Show,
	Switch,
	createEffect,
	createMemo,
	createSignal,
	onCleanup,
	onSettled,
} from 'solid-js';

import type { JsonValue } from '~/json';
import type {
	FieldChange,
	Object as DiscordObject,
	ObjectField,
	ObjectKind,
	ObjectPlace,
} from '~/studio/engine/rust/world-objects.gen';
import type { PhoneControl } from '~/studio/phone-control';
import { setOutlinedNodes } from '~/studio/sim/outlined-nodes';
import { Button } from '~/ui';

import {
	pickedNodes,
	pickingObject,
	setObjectsOpen,
	setPickedNodes,
	setPickingObject,
} from './object-picks';
import { colorText, fieldText, readField, withRole } from './object-values';

type FieldProps = {
	field: ObjectField;
	onChange: (change: FieldChange) => void;
	onProblem: (problem: string) => void;
};

const KINDS: Record<ObjectKind, string> = {
	message: 'Message',
	user: 'Person',
	member: 'Member',
	role: 'Role',
	channel: 'Channel',
	guild: 'Server',
};
const REFRESH_MS = 1000;
const NONE = '';

function placeKey({ kind, id, within }: ObjectPlace): string {
	return `${kind}:${within}:${id}`;
}

function FieldInput(props: FieldProps) {
	const isLocked = () => props.field.locked !== null;
	const text = () => fieldText(props.field);

	function set(value: JsonValue) {
		props.onChange({ to: 'value', value });
	}

	function write(written: string) {
		try {
			set(readField(props.field, written));
		} catch (error) {
			props.onProblem((error as Error).message);
		}
	}

	return (
		<Switch
			fallback={
				<input
					class='pg-input object-input'
					aria-label={props.field.name}
					inputmode={props.field.holds === 'number' ? 'numeric' : undefined}
					readonly={isLocked()}
					value={text()}
					onChange={(event) => write(event.currentTarget.value)}
				/>
			}
		>
			<Match when={props.field.holds === 'switch' && !isLocked()}>
				<select
					class='pg-input'
					aria-label={props.field.name}
					value={text()}
					onChange={(event) => write(event.currentTarget.value)}
				>
					<Show when={text() === NONE}>
						<option value={NONE}>Not set</option>
					</Show>
					<option value='true'>true</option>
					<option value='false'>false</option>
				</select>
			</Match>
			<Match when={props.field.holds === 'color' && !isLocked()}>
				<input
					type='color'
					class='object-color'
					aria-label={props.field.name}
					value={colorText(props.field.value)}
					onChange={(event) => write(event.currentTarget.value)}
				/>
				<code>{text()}</code>
			</Match>
			<Match when={props.field.holds === 'roles'}>
				<div class='object-roles'>
					<For each={props.field.choices} keyed={(choice) => choice.value}>
						{(choice) => (
							<label>
								<input
									type='checkbox'
									checked={
										Array.isArray(props.field.value) &&
										props.field.value.includes(choice().value)
									}
									onChange={(event) =>
										set(
											withRole(
												props.field.value,
												choice().value,
												event.currentTarget.checked,
											),
										)
									}
								/>
								{choice().label}
							</label>
						)}
					</For>
				</div>
			</Match>
			<Match when={props.field.choices.length > 0 && !isLocked()}>
				<select
					class='pg-input'
					aria-label={props.field.name}
					value={text()}
					onChange={(event) => write(event.currentTarget.value)}
				>
					<Show when={text() === NONE}>
						<option value={NONE}>Not set</option>
					</Show>
					<For each={props.field.choices} keyed={(choice) => choice.value}>
						{(choice) => <option value={choice().value}>{choice().label}</option>}
					</For>
				</select>
			</Match>
			<Match when={props.field.holds === 'object' || props.field.holds === 'list'}>
				<textarea
					class='pg-input object-json'
					aria-label={props.field.name}
					rows={Math.min(text().split('\n').length, 8)}
					readonly={isLocked()}
					value={text()}
					onChange={(event) => write(event.currentTarget.value)}
				/>
			</Match>
		</Switch>
	);
}

function FieldRow(props: FieldProps) {
	const isNull = () => props.field.present && props.field.value === null;

	return (
		<div class='console-row object-field'>
			<code class='object-name'>{props.field.name}</code>
			<FieldInput {...props} />
			<Show when={props.field.locked}>
				{(reason) => (
					<span class='console-muted' title={reason()}>
						Locked: {reason()}
					</span>
				)}
			</Show>
			<Show when={!props.field.locked && props.field.nullable}>
				<button
					type='button'
					class={['world-target', { active: isNull() }]}
					aria-pressed={isNull() ? 'true' : 'false'}
					title='Discord sends the field without a value'
					onClick={() => props.onChange({ to: 'value', value: null })}
				>
					null
				</button>
			</Show>
			<Show when={!props.field.locked && props.field.optional}>
				<button
					type='button'
					class={['world-target', { active: !props.field.present }]}
					aria-pressed={props.field.present ? 'false' : 'true'}
					title='Discord leaves the field out'
					onClick={() => props.onChange({ to: 'absent' })}
				>
					absent
				</button>
			</Show>
		</div>
	);
}

/**
 * The data behind what is on the simulated phone: tap a message to read and change it, its author, their roles, the channel
 * and the server. Changes reach addons as the events Discord sends, and only this phone's copy changes.
 * @param props The phone.
 * @returns The section.
 */
export function ObjectPanel(props: { control: PhoneControl }) {
	const [objects, setObjects] = createSignal<DiscordObject[]>([]);
	const [chosen, setChosen] = createSignal(NONE);
	const [canUndo, setCanUndo] = createSignal(false);
	const [problem, setProblem] = createSignal<string | null>(null);
	const shown = createMemo(
		() => objects().find((object) => placeKey(object.place) === chosen()) ?? objects()[0],
	);
	const editable = createMemo(() => shown()?.fields.filter((field) => !field.locked) ?? []);
	const locked = createMemo(() => shown()?.fields.filter((field) => field.locked) ?? []);
	let pointed = 0;

	async function attempt(work: () => Promise<void>) {
		try {
			await work();
			setProblem(null);
		} catch (error) {
			setProblem((error as Error).message);
		}
	}

	async function refresh() {
		const places = objects().map((object) => object.place);

		if (places.length === 0 || !props.control.phone.on) {
			return;
		}

		const read = await props.control.objects({ command: 'read', places }).catch(() => null);

		if (read && JSON.stringify(read.objects) !== JSON.stringify(objects())) {
			setObjects(read.objects);
		}

		setCanUndo(read?.can_undo ?? false);
	}

	function open(nodes: readonly number[]) {
		return attempt(async () => {
			const read = await props.control.objects({ command: 'at', nodes: [...nodes] });

			setObjects(read.objects);
			setCanUndo(read.can_undo);
			setChosen(NONE);
		});
	}

	function change(field: string, wanted: FieldChange) {
		const place = shown()?.place;

		return attempt(async () => {
			if (place) {
				await props.control.editObject({ place, field, change: wanted });
				await refresh();
			}
		});
	}

	function undo() {
		return attempt(async () => {
			await props.control.undoObject();
			await refresh();
		});
	}

	async function point(place: ObjectPlace | undefined) {
		const asked = ++pointed;
		const nodes = place ? await props.control.nodesShowing(place).catch(() => []) : [];

		if (asked === pointed) {
			setOutlinedNodes(new Set(nodes));
		}
	}

	createEffect(pickedNodes, (picked) => {
		if (picked.length > 0) {
			void open(picked);
		}
	});
	createEffect(
		() => pickingObject() || objects().length > 0,
		(isOpen) => {
			setObjectsOpen(isOpen);
		},
	);

	onSettled(() => {
		const timer = setInterval(() => void refresh(), REFRESH_MS);

		return () => clearInterval(timer);
	});
	onCleanup(() => {
		setPickingObject(false);
		setPickedNodes([]);
		setObjectsOpen(false);
		void point(undefined);
	});

	return (
		<section
			class='object-panel'
			aria-label='Data'
			onPointerLeave={() => void point(undefined)}
		>
			<div class='console-row'>
				<span class='console-muted'>Data</span>
				<Button
					variant={pickingObject() ? 'primary' : 'secondary'}
					size='sm'
					aria-pressed={pickingObject() ? 'true' : 'false'}
					onClick={() => setPickingObject(!pickingObject())}
				>
					{pickingObject() ? 'Tap something on the phone…' : 'Pick on the phone'}
				</Button>
				<Button
					variant='secondary'
					size='sm'
					disabled={!canUndo()}
					onClick={() => void undo()}
				>
					Undo change
				</Button>
				<Show when={objects().length > 0}>
					<Button
						variant='secondary'
						size='sm'
						onClick={() => {
							setObjects([]);
							void point(undefined);
						}}
					>
						Close
					</Button>
				</Show>
				<Show when={objects().length === 0}>
					<span class='console-muted'>
						Tap a message to change it, its author, the channel or the server.
					</span>
				</Show>
			</div>
			<Show when={objects().length > 0}>
				<div class='console-row' role='tablist' aria-label='Data'>
					<For each={objects()} keyed={(object) => placeKey(object.place)}>
						{(object) => {
							const isShown = () => shown()?.place === object().place;

							return (
								<button
									type='button'
									role='tab'
									class={['world-target', { active: isShown() }]}
									aria-selected={isShown() ? 'true' : 'false'}
									onPointerEnter={() => void point(object().place)}
									onFocus={() => void point(object().place)}
									onClick={() => setChosen(placeKey(object().place))}
								>
									{KINDS[object().place.kind]}
									<Show when={object().title}>: {object().title}</Show>
								</button>
							);
						}}
					</For>
				</div>
			</Show>
			<Show when={problem()}>{(error) => <pre class='console-pre'>{error()}</pre>}</Show>
			<Show when={shown()}>
				{(object) => (
					<div onPointerEnter={() => void point(object().place)}>
						<For
							each={editable()}
							keyed={(field) => `${placeKey(object().place)}:${field.name}`}
						>
							{(field) => (
								<FieldRow
									field={field()}
									onChange={(wanted) => void change(field().name, wanted)}
									onProblem={setProblem}
								/>
							)}
						</For>
						<Show when={locked().length > 0}>
							<details>
								<summary class='console-muted'>
									{locked().length} fields Discord never changes this way
								</summary>
								<For
									each={locked()}
									keyed={(field) => `${placeKey(object().place)}:${field.name}`}
								>
									{(field) => (
										<FieldRow
											field={field()}
											onChange={() => undefined}
											onProblem={setProblem}
										/>
									)}
								</For>
							</details>
						</Show>
					</div>
				)}
			</Show>
		</section>
	);
}
