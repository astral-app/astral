import './builders.css';

import { For, Show } from 'solid-js';

import { KindIcon } from '~/studio/projects/kind-icon';
import { kindEntry } from '~/studio/projects/kinds';
import type { Studio } from '~/studio/studio';
import { kindOf } from '~/studio/workspace/projects';
import type { Workspace } from '~/studio/workspace/workspace';
import { Button } from '~/ui';
import { ChevronLeftIcon } from '~/ui/icons';

import { PART_KINDS, type PartKind } from './bundle-parts';
import { Details, Section } from './parts';

type BundleBuilderProps = { studio: Studio; workspace: Workspace };
type PartRowProps = BundleBuilderProps & { kind: PartKind };
type BundleBarProps = { workspace: Workspace };

const NONE = '';
const CARRIED = 'carried';

function PartRow(props: PartRowProps) {
	const projects = () => props.workspace.projects;
	const label = () => kindEntry(props.kind).label;
	const part = () => props.studio.bundle.parts[props.kind];
	const saved = () => projects().addon(part()?.id);
	const carried = () => part()?.id === '';
	const chosen = () => (carried() ? CARRIED : (saved()?.id ?? NONE));
	const choices = () =>
		projects().projects.flatMap((project) => {
			const addons = project.addons.filter((addon) => kindOf(addon) === props.kind);

			return addons.length > 0 ? [{ name: project.name, addons }] : [];
		});
	const deleted = () => part() && !saved() && !carried();
	const elsewhere = () =>
		Boolean(saved()?.files) && props.studio.packed(props.kind).files.length === 0;

	function choose(value: string) {
		if (value !== CARRIED) {
			void props.workspace.setPart(props.kind, value || undefined);
		}
	}

	return (
		<div class='bundle-row' data-part={props.kind}>
			<KindIcon kind={props.kind} class='bundle-icon' />
			<span class='builder-label'>{label()}</span>
			<select
				class='builder-input'
				aria-label={label()}
				value={chosen()}
				onChange={(event) => choose(event.currentTarget.value)}
			>
				<option value={NONE} selected={chosen() === NONE}>
					None
				</option>
				<Show when={carried()}>
					<option value={CARRIED} selected>
						{part()?.name}
					</option>
				</Show>
				<For each={choices()}>
					{(project) => (
						<optgroup label={project.name}>
							<For each={project.addons}>
								{(addon) => (
									<option value={addon.id} selected={chosen() === addon.id}>
										{addon.name}
									</option>
								)}
							</For>
						</optgroup>
					)}
				</For>
			</select>
			<Show
				when={chosen() !== NONE}
				fallback={
					<Button
						class='builder-add'
						variant='secondary'
						size='sm'
						aria-label={`New ${label().toLowerCase()}`}
						onClick={() => void props.workspace.newPart(props.kind)}
					>
						New
					</Button>
				}
			>
				<Button
					class='builder-add'
					variant='secondary'
					size='sm'
					aria-label={`Edit ${label().toLowerCase()}`}
					onClick={() => void props.workspace.editPart(props.kind)}
				>
					Edit
				</Button>
			</Show>
			<Show when={deleted()}>
				<p class='builder-help bundle-note'>{part()?.name} was deleted.</p>
			</Show>
			<Show when={elsewhere()}>
				<p class='builder-help bundle-note'>
					Its files are in the browser you added them in. Export the bundle there.
				</p>
			</Show>
		</div>
	);
}

/**
 * The bundle form: details, then the theme and packs it is made of, each picked from the projects or made new.
 * @param props The studio and the workspace.
 * @returns The builder.
 */
export function BundleBuilder(props: BundleBuilderProps) {
	const count = () =>
		PART_KINDS.filter((kind) => {
			const part = props.studio.bundle.parts[kind];

			return part && (part.id === '' || props.workspace.projects.addon(part.id));
		}).length;

	return (
		<>
			<Details addon={props.studio.bundle} />
			<Section
				title='Parts'
				help='Pick from your projects or make a new one. The phone shows them all. Whoever applies the bundle keeps their own choice for parts you leave out.'
				meta={`${count()} of ${PART_KINDS.length}`}
				wide
			>
				<div class='bundle-rows'>
					<For each={PART_KINDS}>
						{(kind) => (
							<PartRow
								kind={kind}
								studio={props.studio}
								workspace={props.workspace}
							/>
						)}
					</For>
				</div>
			</Section>
		</>
	);
}

/**
 * The way back to a bundle while one of its parts is open.
 * @param props The workspace.
 * @returns The bar, or nothing outside a bundle.
 */
export function BundleBar(props: BundleBarProps) {
	return (
		<Show when={props.workspace.around}>
			{(bundle) => (
				<div class='bundle-bar'>
					<Button
						class='builder-add'
						variant='secondary'
						size='sm'
						onClick={() => void props.workspace.backToBundle()}
					>
						<ChevronLeftIcon />
						Back to {bundle().name}
					</Button>
					<span class='builder-meta'>The phone shows the whole bundle.</span>
				</div>
			)}
		</Show>
	);
}
