import { Show, createEffect, createSignal } from 'solid-js';

import {
	phoenixPreview,
	phoenixSheet,
	type PhoenixNode,
	type PhoenixSheet as BuiltSheet,
} from '~/playground/engine/preview';
import type { JsonValue } from '~/server/sync';

import type { SheetEntry, ToastEntry } from './report';

import { PhoenixScreen } from './phoenix-view';

// UNKNOWN: a sheet action carries whatever text its input holds, like Discord's own sheets.
export type Act = (action: string, value?: unknown) => void;

export type PhoenixToastProps = {
	entry: ToastEntry;
	leaving?: boolean;
	press: (button: number) => void;
	close: () => void;
};

export type PhoenixSheetProps = { entry: SheetEntry; act: Act; dismiss: () => void };

type Target = { prefix: string; index: number };

const TOAST_PREFIX = 'astral.toast.';
const SHEET_PREFIX = 'astral.sheet.';
const INPUT_PREFIX = 'astral.input.';

function targetOf(element: EventTarget | null, prefix: string): Target | undefined {
	const id =
		element instanceof Element
			? element.closest<HTMLElement>('[data-phoenix-id]')?.dataset.phoenixId
			: undefined;
	const index = id?.startsWith(prefix) ? Number(id.split('.').at(-1)) : Number.NaN;

	return Number.isInteger(index) && index > 0 ? { prefix, index } : undefined;
}

const typedBySheet = new Map<number, Map<number, string>>();

function withTyped(node: PhoenixNode, typed: Map<number, string>): PhoenixNode {
	const id = node.props.accessibilityId;
	const index =
		typeof id === 'string' && id.startsWith(INPUT_PREFIX) ? Number(id.split('.').at(-1)) : 0;
	const value = typed.get(index);
	const props = value === undefined ? node.props : { ...node.props, value };

	return { ...node, props, children: node.children.map((child) => withTyped(child, typed)) };
}

function inputOf(event: Event): HTMLInputElement | undefined {
	return event.target instanceof HTMLInputElement ? event.target : undefined;
}

/**
 * A plugin's toast, drawn from the node tree astral's core sends to Discord.
 * @param props The toast, the button handler and the close handler.
 * @returns The toast; tapping outside a button closes it.
 */
export function PhoenixToast(props: PhoenixToastProps) {
	const [node, setNode] = createSignal<PhoenixNode>();

	createEffect(
		() => JSON.stringify(props.entry),
		(spec) => {
			phoenixPreview('toast', JSON.parse(spec) as JsonValue).then(setNode, () => setNode());
		},
	);

	function tap(event: MouseEvent) {
		const button = targetOf(event.target, TOAST_PREFIX);

		if (button) {
			props.press(button.index);
		} else {
			props.close();
		}
	}

	return (
		<div
			class={['phoenix-toast', { leaving: props.leaving }]}
			role='presentation'
			onClick={tap}
		>
			<Show when={node()}>{(built) => <PhoenixScreen node={built()} fit />}</Show>
		</div>
	);
}

/**
 * A plugin's bottom sheet, drawn from the node tree astral's core sends to Discord.
 * @param props The sheet, the action handler and the dismiss handler.
 * @returns The sheet over its backdrop, reporting presses and typing back as actions.
 */
export function PhoenixSheet(props: PhoenixSheetProps) {
	const [built, setBuilt] = createSignal<BuiltSheet>();
	const spec = () => props.entry.spec ?? {};

	function typed() {
		const existing = typedBySheet.get(props.entry.id) ?? new Map<number, string>();

		typedBySheet.set(props.entry.id, existing);

		return existing;
	}

	createEffect(
		() => JSON.stringify(spec()),
		(text) => {
			phoenixSheet(JSON.parse(text) as JsonValue).then(
				(sheet) => setBuilt({ ...sheet, node: withTyped(sheet.node, typed()) }),
				() => setBuilt(),
			);
		},
	);

	function input(index: number) {
		return built()?.inputs[index - 1];
	}

	function press(event: MouseEvent) {
		if (event.target === event.currentTarget) {
			if (spec().dismissable !== false) {
				props.dismiss();
			}

			return;
		}

		const pressed = targetOf(event.target, SHEET_PREFIX);
		const target = pressed && built()?.actions[pressed.index - 1];

		if (!target) {
			return;
		}

		if ('send' in target) {
			props.act(input(target.send)?.action ?? '', typed().get(target.send) ?? '');
		} else {
			props.act(target.action);
		}
	}

	function change(event: Event) {
		const field = inputOf(event);
		const target = targetOf(field ?? null, INPUT_PREFIX);

		if (!field || !target) {
			return;
		}

		typed().set(target.index, field.value);

		const action = input(target.index)?.change;

		if (action) {
			props.act(action, field.value);
		}
	}

	function submit(event: KeyboardEvent) {
		const field = inputOf(event);
		const target = targetOf(field ?? null, INPUT_PREFIX);
		const action = target && input(target.index)?.action;

		if (event.key !== 'Enter' || !field || !action) {
			return;
		}

		event.preventDefault();
		props.act(action, field.value);
	}

	return (
		<div class='backdrop' role='presentation' onClick={press}>
			<div
				class={['sheet', 'phoenix-sheet', { expanded: spec().expanded }]}
				onInput={change}
				onKeyDown={submit}
			>
				<Show when={spec().grabber !== false}>
					<div class='grabber' />
				</Show>
				<Show when={built()}>{(sheet) => <PhoenixScreen node={sheet().node} fit />}</Show>
			</div>
		</div>
	);
}
