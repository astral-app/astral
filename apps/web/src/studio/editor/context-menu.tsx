import {
	Menu,
	MenuContent,
	MenuContextTrigger,
	MenuGroup,
	MenuItem,
	MenuSeparator,
	MenuSub,
	MenuSubContent,
	MenuSubTrigger,
} from '@ui-sdk/solid/menu';
import { createFormatForDisplay } from '@tanstack/solid-hotkeys';
import { openSearchPanel, selectNextOccurrence, selectSelectionMatches } from '@codemirror/search';
import type { EditorView } from '@codemirror/view';
import { For, Show, createSignal } from 'solid-js';

import type { PluginFiles } from '~/studio/workspace/plugin-files';
import {
	ChevronRightIcon,
	ClipboardIcon,
	CopyIcon,
	PencilIcon,
	SearchIcon,
	WandIcon,
	type Icon,
} from '~/ui/icons';

import { applyReshape, callsAt, isLua, reshapesAt } from './language-server';
import { goToSymbol, showCalls } from './navigation-panel';
import type { Reshape } from './reshape';

type Keys = Parameters<ReturnType<typeof createFormatForDisplay>>[0];

type EditorAction = {
	id: string;
	label: string;
	keys: Keys;
	icon?: Icon;
	needsSelection?: boolean;
	available?: (editor: EditorView) => boolean;
	run: (editor: EditorView, props: EditorMenuProps) => void | Promise<void>;
};

type Context = { available: Set<string>; selection: boolean; reshapes: Reshape[] };

export type EditorMenuProps = {
	editor: () => EditorView | undefined;
	onFormat: () => void;
	onChangeFiles: (files: PluginFiles, label: string) => void;
	ref: (element: HTMLDivElement) => void;
	class: string;
};

function changeAll(editor: EditorView) {
	if (editor.state.selection.main.empty) {
		selectNextOccurrence(editor);
	}

	selectSelectionMatches(editor);
}

async function paste(editor: EditorView) {
	const text = await navigator.clipboard.readText();

	editor.dispatch(editor.state.replaceSelection(text));
}

const GROUPS: EditorAction[][] = [
	[
		{
			id: 'find',
			label: 'Find and replace',
			keys: 'Mod+F',
			icon: SearchIcon,
			run: (editor) => void openSearchPanel(editor),
		},
		{
			id: 'changeAll',
			label: 'Change all occurrences',
			keys: 'Mod+Shift+L',
			icon: PencilIcon,
			run: changeAll,
		},
		{
			id: 'format',
			label: 'Format document',
			keys: 'Alt+Shift+F',
			icon: WandIcon,
			run: (_, props) => props.onFormat(),
		},
	],
	[
		{
			id: 'goToSymbol',
			label: 'Go to symbol',
			keys: 'Mod+Shift+O',
			available: isLua,
			run: (editor) => void goToSymbol(editor),
		},
		{
			id: 'showCalls',
			label: 'Show calls',
			keys: 'Alt+F12',
			available: (editor) => isLua(editor) && callsAt(editor) !== undefined,
			run: (editor) => void showCalls(editor),
		},
	],
	[
		{
			id: 'cut',
			label: 'Cut',
			keys: 'Mod+X',
			needsSelection: true,
			run: () => void document.execCommand('cut'),
		},
		{
			id: 'copy',
			label: 'Copy',
			keys: 'Mod+C',
			icon: CopyIcon,
			needsSelection: true,
			run: () => void document.execCommand('copy'),
		},
		{
			id: 'paste',
			label: 'Paste',
			keys: 'Mod+V',
			icon: ClipboardIcon,
			available: () => typeof navigator.clipboard?.readText === 'function',
			run: paste,
		},
	],
];

const EMPTY: Context = { available: new Set(), selection: false, reshapes: [] };

/**
 * The editor's area with the site's right-click menu in place of the browser's: right-click, long press,
 * Shift+F10 or the menu key open it at the pointer or the caret.
 * @param props The editor once it loads, and the class and ref for the area CodeMirror mounts in.
 * @returns The area and its menu.
 */
export function EditorMenu(props: EditorMenuProps) {
	let area!: HTMLDivElement;
	const format = createFormatForDisplay();
	const [context, setContext] = createSignal<Context>(EMPTY);

	// What applies right now: actions this editor has, and whether there's text to cut or copy.
	function refresh(open: boolean) {
		const editor = props.editor();

		if (!open || !editor) {
			return;
		}

		const available = new Set(
			GROUPS.flat()
				.filter((action) => action.available?.(editor) ?? true)
				.map((action) => action.id),
		);
		const selection = editor.state.selection.ranges.some((range) => !range.empty);

		setContext({ available, selection, reshapes: isLua(editor) ? reshapesAt(editor) : [] });
	}

	function shown(group: EditorAction[]) {
		return group.filter((action) => context().available.has(action.id));
	}

	function groups() {
		return GROUPS.map(shown).filter((group) => group.length > 0);
	}

	// The menu hands focus back to the editor first, so actions that need text focus (the clipboard) run.
	function whenFocused(use: (editor: EditorView) => void) {
		const editor = props.editor();

		if (!editor) {
			return;
		}

		setTimeout(() => {
			editor.focus();
			use(editor);
		}, 0);
	}

	function run(action: EditorAction) {
		whenFocused((editor) => void action.run(editor, props));
	}

	function reshape(change: Reshape) {
		whenFocused((editor) => applyReshape(editor, change, props.onChangeFiles));
	}

	function input() {
		return area.querySelector<HTMLElement>('.cm-content');
	}

	return (
		<Menu onOpenChange={(open) => refresh(open)}>
			<MenuContextTrigger
				ref={(element: HTMLDivElement) => {
					area = element;
					props.ref(element);
				}}
				class={props.class}
			/>
			<MenuContent class='pg-actions pg-editor-menu' finalFocus={input}>
				<For each={groups()}>
					{(group, index) => (
						<>
							<Show when={index() > 0}>
								<MenuSeparator />
							</Show>
							<MenuGroup>
								<For each={group}>
									{(action) => (
										<MenuItem
											disabled={action.needsSelection && !context().selection}
											onSelect={() => run(action)}
										>
											<Show
												when={action.icon}
												fallback={
													<span
														class='pg-editor-menu-gap'
														aria-hidden='true'
													/>
												}
											>
												{action.icon?.({})}
											</Show>
											<span class='pg-actions-text'>{action.label}</span>
											<kbd class='pg-kbd'>{format(action.keys)}</kbd>
										</MenuItem>
									)}
								</For>
							</MenuGroup>
						</>
					)}
				</For>
				<Show when={context().reshapes.length > 0}>
					<MenuSeparator />
					<MenuSub>
						<MenuSubTrigger data-slot='menu-item'>
							<WandIcon />
							<span class='pg-actions-text'>Refactor</span>
							<ChevronRightIcon />
						</MenuSubTrigger>
						<MenuSubContent class='pg-actions'>
							<For each={context().reshapes}>
								{(change) => (
									<MenuItem
										disabled={change.reason !== undefined}
										onSelect={() => reshape(change)}
									>
										<span class='pg-actions-text'>
											{change.title}
											<Show when={change.reason}>
												<small class='pg-editor-menu-reason'>
													{change.reason}
												</small>
											</Show>
										</span>
									</MenuItem>
								)}
							</For>
						</MenuSubContent>
					</MenuSub>
				</Show>
			</MenuContent>
		</Menu>
	);
}
