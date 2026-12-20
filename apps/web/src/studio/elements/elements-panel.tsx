import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';

import type { PhoneControl } from '~/studio/phone-control';
import { Button } from '~/ui';

import {
	elementBranches,
	elementSelector,
	recordElements,
	type ElementBranch,
	type RecordedElement,
} from './element-recorder';

type ElementsPanelProps = { control: PhoneControl };
type BranchProps = { branch: ElementBranch; depth: number };

const MAX_LISTED = 400;

function Branch(props: BranchProps) {
	const [open, setOpen] = createSignal(props.depth < 3);

	return (
		<li class='element-branch'>
			<button
				type='button'
				class='element-name'
				style={{ 'padding-left': `${props.depth * 14}px` }}
				onClick={() => setOpen(!open())}
			>
				<span class='element-toggle'>
					{props.branch.children.length > 0 ? (open() ? '▾' : '▸') : ''}
				</span>
				<span class='element-id'>{props.branch.id}</span>
				<span class='element-kind'>{props.branch.kind}</span>
			</button>
			<Show when={open() && props.branch.children.length > 0}>
				<ul class='element-tree'>
					<For each={props.branch.children}>
						{(child) => <Branch branch={child} depth={props.depth + 1} />}
					</For>
				</ul>
			</Show>
		</li>
	);
}

/**
 * The element IDs Discord lays out: the current screen as a tree, and every ID recorded since the panel opened.
 * @param props The phone.
 * @returns The panel.
 */
export function ElementsPanel(props: ElementsPanelProps) {
	const recorded = new Map<string, RecordedElement>();
	const [version, setVersion] = createSignal(0);
	const [query, setQuery] = createSignal('');
	const [copied, setCopied] = createSignal('');

	createEffect(
		() => props.control.phone.frame,
		(frame) => {
			if (frame && recordElements(recorded, frame.tree, frame.route)) {
				setVersion((value) => value + 1);
			}
		},
	);

	const branches = createMemo(() => {
		const frame = props.control.phone.frame;

		return frame ? elementBranches(frame.tree) : [];
	});

	const listed = createMemo(() => {
		version();
		const needle = query().trim().toLowerCase();

		return [...recorded.values()]
			.filter((element) => !needle || elementSelector(element).toLowerCase().includes(needle))
			.toSorted((left, right) => left.id.localeCompare(right.id))
			.slice(0, MAX_LISTED);
	});

	const count = () => {
		version();

		return recorded.size;
	};

	async function copy(element: RecordedElement) {
		await navigator.clipboard.writeText(element.id);
		setCopied(element.id);
	}

	function clear() {
		recorded.clear();
		setVersion((value) => value + 1);
	}

	return (
		<div class='elements-panel'>
			<section class='elements-column'>
				<header class='elements-head'>This screen</header>
				<Show
					when={branches().length > 0}
					fallback={
						<div class='console-empty'>Turn the phone on to see its elements.</div>
					}
				>
					<ul class='element-tree'>
						<For each={branches()}>
							{(branch) => <Branch branch={branch} depth={0} />}
						</For>
					</ul>
				</Show>
			</section>
			<section class='elements-column'>
				<header class='elements-head'>
					<span>Recorded ({count()})</span>
					<input
						class='elements-search'
						type='search'
						placeholder='Filter by ID'
						value={query()}
						onInput={(event) => setQuery(event.currentTarget.value)}
					/>
					<Button variant='secondary' size='sm' onClick={clear}>
						Clear
					</Button>
				</header>
				<Show
					when={listed().length > 0}
					fallback={
						<div class='console-empty'>
							Open screens on the phone to record their elements.
						</div>
					}
				>
					<ul class='element-list'>
						<For each={listed()}>
							{(element) => (
								<li class='element-recorded'>
									<button
										type='button'
										class='element-name'
										title={`Copy ${element.id}`}
										onClick={() => copy(element)}
									>
										<span class='element-id'>{element.id}</span>
										<span class='element-kind'>
											{copied() === element.id ? 'copied' : element.kind}
										</span>
									</button>
									<span class='element-stack'>{elementSelector(element)}</span>
									<span class='element-routes'>{element.routes.join(', ')}</span>
								</li>
							)}
						</For>
					</ul>
				</Show>
			</section>
		</div>
	);
}
