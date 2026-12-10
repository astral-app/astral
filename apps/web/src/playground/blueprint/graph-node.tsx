import { For, Show, onSettled } from 'solid-js';

import { XIcon } from '~/ui/icons';

import type { GraphNode as Node, Pin, Spec } from './engine';

import { type PinOffsets, type PinSide, offsetWithin, pinKey } from './geometry';
import { Control } from './control';

type GraphNodeProps = {
	node: Node;
	spec: Spec;
	linked: Set<string>;
	selected: boolean;
	select: () => void;
	drag: (event: PointerEvent) => void;
	wire: (event: PointerEvent, side: PinSide, pin: Pin) => void;
	// UNKNOWN: node values are untyped Lua literals from the engine.
	change: (name: string, value: unknown) => void;
	remove: () => void;
	measured: (offsets: PinOffsets) => void;
};

type PinRowProps = GraphNodeProps & { pin: Pin; side: PinSide };

/**
 * One pin: its dot, its label and, for an unwired input, an inline control.
 * @param props The node's props plus the pin and its side.
 * @returns The pin row.
 */
function PinRow(props: PinRowProps) {
	const connected = () => props.linked.has(pinKey(props.side, props.pin.name));

	return (
		<div class={['graph-pin', `graph-pin-${props.side}`]}>
			<Show when={props.side === 'out'}>
				<span class='graph-pin-label'>{props.pin.label}</span>
			</Show>
			<span
				class={['pin-dot', `pin-${props.pin.kind}`, { connected: connected() }]}
				data-node={props.node.id}
				data-side={props.side}
				data-pin={props.pin.name}
				data-kind={props.pin.kind}
				role='button'
				tabindex='-1'
				aria-label={`${props.pin.label || props.pin.name} pin`}
				onPointerDown={(event) => props.wire(event, props.side, props.pin)}
			/>
			<Show when={props.side === 'in'}>
				<Show when={props.pin.label}>
					<span class='graph-pin-label'>{props.pin.label}</span>
				</Show>
				<Show when={props.pin.control && !connected() ? props.pin.control : undefined}>
					{(control) => (
						<Control
							control={control()}
							value={props.node.values[props.pin.name]}
							label={props.pin.label || props.pin.name}
							change={(value) => props.change(props.pin.name, value)}
						/>
					)}
				</Show>
			</Show>
		</div>
	);
}

/**
 * A node card on the canvas: a draggable title, its fields and its pins. Reports pin centres as it resizes.
 * @param props The node, its spec, which pins are wired and the canvas callbacks.
 * @returns The node card.
 */
export function GraphNode(props: GraphNodeProps) {
	let box: HTMLDivElement | undefined;

	function report() {
		if (!box) {
			return;
		}

		const offsets: PinOffsets = {};

		for (const dot of box.querySelectorAll<HTMLElement>('.pin-dot')) {
			offsets[pinKey(dot.dataset.side as PinSide, dot.dataset.pin ?? '')] = offsetWithin(
				dot,
				box,
			);
		}

		props.measured(offsets);
	}

	onSettled(() => {
		if (!box) {
			return;
		}

		const observer = new ResizeObserver(report);

		observer.observe(box);
		report();

		return () => observer.disconnect();
	});

	return (
		<div
			ref={(element) => (box = element)}
			class={['graph-node', `role-${props.spec.role}`, { selected: props.selected }]}
			style={{
				transform: `translate(${props.node.x}px, ${props.node.y}px)`,
				'--node': props.spec.color,
			}}
			onPointerDown={() => props.select()}
			role='group'
			aria-label={props.spec.title}
		>
			<div
				class='graph-node-title'
				onPointerDown={(event) => props.drag(event)}
				role='presentation'
			>
				<span>{props.spec.title}</span>
				<Show when={props.spec.role !== 'root'}>
					<button
						class='graph-node-remove'
						type='button'
						aria-label='Remove node'
						title='Remove node'
						onPointerDown={(event) => event.stopPropagation()}
						onClick={() => props.remove()}
					>
						<XIcon />
					</button>
				</Show>
			</div>
			<Show when={props.spec.note}>
				<div class='graph-note'>{props.spec.note}</div>
			</Show>
			<Show when={props.spec.fields.length > 0}>
				<div class='graph-fields'>
					<For each={props.spec.fields} keyed={(field) => field.name}>
						{(field) => (
							<label class='graph-field'>
								<span>{field().label}</span>
								<Control
									control={field().control}
									value={props.node.values[field().name]}
									label={field().label}
									change={(value) => props.change(field().name, value)}
								/>
							</label>
						)}
					</For>
				</div>
			</Show>
			<div class='graph-pins'>
				<div class='graph-pins-in'>
					<For each={props.spec.inputs} keyed={(pin) => pin.name}>
						{(pin) => <PinRow {...props} pin={pin()} side='in' />}
					</For>
				</div>
				<div class='graph-pins-out'>
					<For each={props.spec.outputs} keyed={(pin) => pin.name}>
						{(pin) => <PinRow {...props} pin={pin()} side='out' />}
					</For>
				</div>
			</div>
		</div>
	);
}
