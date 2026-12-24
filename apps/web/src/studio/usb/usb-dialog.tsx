import './usb-dialog.css';
import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Show, createSignal, onSettled } from 'solid-js';

import { fetchLatestRelease, formatSize, type Release } from '~/install/release';
import type { Session } from '~/studio/session';
import { Button, TextField } from '~/ui';

import { screenFraction } from '../mirror-pick';
import { apksIn } from './apks';
import { connectPhone } from './connect';
import { UsbMirror } from './usb-mirror';
import type { PhoneLogs, UsbPhone } from './usb-phone';

type UsbDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	session: Session;
	push: (() => Promise<void>) | undefined;
};

type StepProps = { phone: UsbPhone };

function messageOf(error: unknown): string {
	return error instanceof Error ? error.message : String(error);
}

function createTask() {
	const [busy, setBusy] = createSignal(false);
	const [note, setNote] = createSignal('');

	async function start(work: () => Promise<string>) {
		setBusy(true);
		setNote('');
		setNote(await work().catch(messageOf));
		setBusy(false);
	}

	return { busy, note, start };
}

function Note(props: { text: string }) {
	return (
		<Show when={props.text}>
			<p class='ws-note' role='status'>
				{props.text}
			</p>
		</Show>
	);
}

function InstallStep(props: StepProps) {
	const task = createTask();
	const [release, setRelease] = createSignal<Release | null>(null);
	const [sent, setSent] = createSignal<number>();
	let chooser: HTMLInputElement | undefined;

	onSettled(() => {
		void fetchLatestRelease().then(setRelease);
	});

	function choose(event: Event & { currentTarget: HTMLInputElement }) {
		const [file] = event.currentTarget.files ?? [];

		if (!file) {
			return;
		}

		event.currentTarget.value = '';
		void task.start(async () => {
			try {
				await props.phone.install(await apksIn(file), setSent);
				await props.phone.openDiscord();

				return `Installed ${file.name} and opened Discord.`;
			} finally {
				setSent(undefined);
			}
		});
	}

	return (
		<section class='usb-step'>
			<h3>Install astral</h3>
			<p class='ws-note'>
				Download the newest build, then choose the file. A Discord from Google Play has to
				be uninstalled on the phone first.
			</p>
			<div class='usb-row'>
				<Show when={release()?.files.apks}>
					{(file) => (
						<a href={file().url} download=''>
							Download astral {release()?.version} ({formatSize(file().size)})
						</a>
					)}
				</Show>
				<Button size='sm' disabled={task.busy()} onClick={() => chooser?.click()}>
					{task.busy() ? 'Installing…' : 'Choose the file…'}
				</Button>
				<input
					type='file'
					accept='.apks,.apk'
					hidden
					ref={(element) => (chooser = element)}
					onChange={choose}
				/>
			</div>
			<Show when={sent() !== undefined}>
				<progress value={sent()} aria-label='Sent to the phone' />
			</Show>
			<Note text={task.note()} />
		</section>
	);
}

function PushStep(props: StepProps & { session: Session; push: () => Promise<void> }) {
	const task = createTask();
	const [code, setCode] = createSignal('');
	const [paired, setPaired] = createSignal(props.phone.open);

	function pair(event: SubmitEvent) {
		event.preventDefault();
		void task.start(async () => {
			await props.phone.pair(code());
			setPaired(true);

			return '';
		});
	}

	function push() {
		void task.start(async () => {
			await props.push();

			return props.session.deviceNotice ?? '';
		});
	}

	return (
		<section class='usb-step'>
			<h3>Push the open addon</h3>
			<Show
				when={paired()}
				fallback={
					<form class='usb-row' onSubmit={pair}>
						<TextField
							label='Pairing code'
							placeholder='From Developer mode in astral’s settings'
							value={code()}
							onInput={(event) => setCode(event.currentTarget.value)}
						/>
						<Button size='sm' type='submit' disabled={task.busy() || !code().trim()}>
							Pair
						</Button>
					</form>
				}
			>
				<Button size='sm' variant='primary' disabled={task.busy()} onClick={push}>
					Push to the phone
				</Button>
				<p class='ws-note'>
					Push to device, hot reload and the phone log in the studio now use this phone.
				</p>
			</Show>
			<Note text={task.note()} />
		</section>
	);
}

function CrashStep(props: StepProps) {
	const task = createTask();
	const [logs, setLogs] = createSignal<PhoneLogs>();

	function read() {
		void task.start(async () => {
			const found = await props.phone.logs();

			setLogs(found);

			return found.crashes.length === 0
				? 'The phone has no crash of Discord written down.'
				: '';
		});
	}

	return (
		<section class='usb-step'>
			<h3>Crash logs</h3>
			<Button size='sm' disabled={task.busy()} onClick={read}>
				{logs() ? 'Read them again' : 'Read the crash logs'}
			</Button>
			<Note text={task.note()} />
			<For each={logs()?.crashes ?? []}>
				{(crash) => (
					<details>
						<summary>
							{crash.time} {crash.title}
						</summary>
						<pre>{crash.text}</pre>
					</details>
				)}
			</For>
			<Show when={logs()?.exits.length}>
				<details>
					<summary>Why Discord last stopped</summary>
					<pre>
						{logs()
							?.exits.map(({ time, reason }) => `${time}  ${reason}`)
							.join('\n')}
					</pre>
				</details>
			</Show>
			<Show when={logs()?.astral}>
				{(lines) => (
					<details>
						<summary>What astral logged</summary>
						<pre>{lines()}</pre>
					</details>
				)}
			</Show>
		</section>
	);
}

function PhoneScreenStep(props: StepProps) {
	const [note, setNote] = createSignal('');
	let canvas: HTMLCanvasElement | undefined;
	let mirror: UsbMirror | undefined;

	onSettled(() => {
		mirror =
			canvas && new UsbMirror(props.phone.dial, { canvas, failed: (text) => setNote(text) });

		return () => mirror?.close();
	});

	function tap(event: MouseEvent) {
		const point =
			canvas && screenFraction(canvas.getBoundingClientRect(), event.clientX, event.clientY);

		if (canvas && point && mirror?.isShowing) {
			void props.phone.tap(point.x, point.y, canvas.width > canvas.height);
		}
	}

	return (
		<section class='usb-screen' aria-label='The phone’s screen'>
			<canvas ref={(element) => (canvas = element)} onClick={tap} />
			<Button size='sm' onClick={() => void props.phone.back()}>
				Back
			</Button>
			<Note text={note()} />
		</section>
	);
}

/**
 * Connects an Android phone by cable: installs astral, pushes the open addon, shows its screen and reads crash logs.
 * @param props Whether it's open, how to close it, the session and how to push the open addon.
 * @returns The dialog.
 */
export default function UsbDialog(props: UsbDialogProps) {
	const task = createTask();

	function connect() {
		void task.start(async () => {
			const phone = await connectPhone();

			if (phone) {
				props.session.useUsbPhone(phone);
			}

			return '';
		});
	}

	return (
		<Dialog open={props.open} onOpenChange={props.onOpenChange}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog usb-dialog'>
				<DialogTitle class='ws-dialog-title'>
					{props.session.usbPhone?.name ?? 'Connect an Android phone'}
				</DialogTitle>
				<Show
					when={props.session.usbPhone}
					keyed
					fallback={
						<>
							<DialogDescription class='ws-dialog-message'>
								Turn on USB debugging in the phone's developer options and plug it
								in. The phone asks whether to allow this computer.
							</DialogDescription>
							<div class='ws-dialog-actions'>
								<Button
									variant='primary'
									size='sm'
									disabled={task.busy()}
									onClick={connect}
								>
									{task.busy() ? 'Waiting for the phone…' : 'Choose the phone…'}
								</Button>
							</div>
							<Note text={task.note()} />
						</>
					}
				>
					{(phone) => (
						<div class='usb-parts'>
							<div class='usb-steps'>
								<InstallStep phone={phone} />
								<Show when={props.push}>
									{(push) => (
										<PushStep
											phone={phone}
											session={props.session}
											push={push()}
										/>
									)}
								</Show>
								<CrashStep phone={phone} />
								<Button size='sm' onClick={() => phone.close()}>
									Disconnect
								</Button>
							</div>
							<PhoneScreenStep phone={phone} />
						</div>
					)}
				</Show>
			</DialogContent>
		</Dialog>
	);
}
