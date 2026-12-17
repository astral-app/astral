import { For, Show, createEffect, createSignal } from 'solid-js';

import { Button } from '~/ui';

import { categoryColor, type Edit, type Lane, type Step } from './engine';
import { FieldEditor } from './field-editor';

export type InspectorProps = {
	step: Step | null;
	lane: Lane | null;
	edit: (...edits: Edit[]) => void;
	close: () => void;
};

type StepFieldsProps = { step: Step; edit: InspectorProps['edit'] };

type LaneFieldsProps = { lane: Lane; edit: InspectorProps['edit'] };

function laneKind(lane: Lane): string {
	if (lane.kind === 'setup') {
		return 'Start';
	}

	return lane.kind === 'reusable' ? 'Reusable steps' : 'Trigger';
}

function StepFields(props: StepFieldsProps) {
	const conditions = () => props.step.branches.filter((branch) => branch.condition);

	return (
		<>
			<span
				class='flow-inspector-category'
				style={{ color: categoryColor(props.step.category) }}
			>
				{props.step.category}
			</span>
			<h3>{props.step.title}</h3>
			<For each={props.step.fields} keyed={(field) => field.pointer}>
				{(field) => (
					<FieldEditor field={field()} values={props.step.values} edit={props.edit} />
				)}
			</For>
			<For each={conditions()} keyed={(branch) => branch.block}>
				{(branch) => (
					<Show when={branch().condition}>
						{(condition) => (
							<div class='flow-condition-editor'>
								<span class='flow-field-label'>{branch().label}</span>
								<FieldEditor
									field={condition()}
									values={props.step.values}
									edit={props.edit}
								/>
							</div>
						)}
					</Show>
				)}
			</For>
			<Show when={props.step.kind === 'router'}>
				<div class='flow-actions'>
					<Button
						variant='secondary'
						size='sm'
						onClick={() => props.edit({ op: 'or_if', pointer: props.step.pointer })}
					>
						Add “or if”
					</Button>
					<Show
						when={!props.step.branches.some((branch) => branch.label === 'Otherwise')}
					>
						<Button
							variant='secondary'
							size='sm'
							onClick={() =>
								props.edit({ op: 'otherwise', pointer: props.step.pointer })
							}
						>
							Add “otherwise”
						</Button>
					</Show>
				</div>
			</Show>
		</>
	);
}

function LaneFields(props: LaneFieldsProps) {
	return (
		<>
			<span
				class='flow-inspector-category'
				style={{ color: categoryColor(props.lane.category) }}
			>
				{laneKind(props.lane)}
			</span>
			<h3>{props.lane.title}</h3>
			<For each={props.lane.fields} keyed={(field) => field.pointer}>
				{(field) => <FieldEditor field={field()} values={[]} edit={props.edit} />}
			</For>
			<Show when={props.lane.kind === 'setup'}>
				<p class='flow-note'>
					Steps here run once, when the plugin starts. Add triggers below to react to
					Discord.
				</p>
			</Show>
		</>
	);
}

/**
 * The drawer beside the flow: the selected step's or trigger's fields, its order, and its Lua.
 * @param props The selected step or lane, how to edit the plugin, and how to close the drawer.
 * @returns The inspector.
 */
export function Inspector(props: InspectorProps) {
	const [lua, setLua] = createSignal<string | null>(null);
	const pointer = () => props.step?.pointer ?? props.lane?.pointer ?? '';
	const block = () => pointer().replace(/\/statements\/\d+$/, '');
	const index = () => Number(/(\d+)$/.exec(pointer())?.[1] ?? 0);
	const code = () => props.step?.code ?? props.lane?.code ?? '';

	createEffect(pointer, () => {
		setLua(null);
	});

	function remove() {
		props.edit({ op: 'remove', pointer: pointer() });
		props.close();
	}

	return (
		<div class='flow-inspector-body'>
			<Show
				when={props.step}
				fallback={
					<Show when={props.lane}>
						{(lane) => <LaneFields lane={lane()} edit={props.edit} />}
					</Show>
				}
			>
				{(step) => <StepFields step={step()} edit={props.edit} />}
			</Show>
			<Show when={pointer()}>
				<div class='flow-actions'>
					<Button
						variant='secondary'
						size='sm'
						disabled={index() === 0}
						onClick={() =>
							props.edit({
								op: 'move',
								pointer: pointer(),
								block: block(),
								index: index() - 1,
							})
						}
					>
						Move earlier
					</Button>
					<Button
						variant='secondary'
						size='sm'
						onClick={() =>
							props.edit({
								op: 'move',
								pointer: pointer(),
								block: block(),
								index: index() + 2,
							})
						}
					>
						Move later
					</Button>
					<Button variant='danger' size='sm' onClick={remove}>
						Delete
					</Button>
				</div>
				<details
					class='flow-lua'
					open={lua() !== null}
					onToggle={(event) => setLua(event.currentTarget.open ? code() : null)}
				>
					<summary>Lua for this {props.step ? 'step' : 'trigger'}</summary>
					<Show when={lua() !== null}>
						<textarea
							class='flow-code-area'
							value={lua() ?? ''}
							onInput={(event) => setLua(event.currentTarget.value)}
						/>
						<Button
							variant='secondary'
							size='sm'
							disabled={lua() === code()}
							onClick={() => {
								const replacement = lua();

								if (replacement !== null) {
									props.edit({
										op: 'replace',
										pointer: pointer(),
										lua: replacement,
									});
								}
							}}
						>
							Apply
						</Button>
					</Show>
				</details>
			</Show>
		</div>
	);
}
