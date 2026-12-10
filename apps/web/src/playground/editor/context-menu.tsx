import {
	Menu,
	MenuContent,
	MenuContextTrigger,
	MenuGroup,
	MenuItem,
	MenuSeparator,
} from '@ui-sdk/solid/menu';
import { createFormatForDisplay } from '@tanstack/solid-hotkeys';
import type * as Monaco from 'monaco-editor/editor/editor.api';
import { For, Show, createSignal } from 'solid-js';

import {
	ClipboardIcon,
	CopyIcon,
	PencilIcon,
	TerminalIcon,
	TocIcon,
	WandIcon,
	type Icon,
} from '~/ui/icons';

type Editor = Monaco.editor.IStandaloneCodeEditor;
type Keys = Parameters<ReturnType<typeof createFormatForDisplay>>[0];

type EditorAction = {
	id: string;
	label: string;
	keys: Keys;
	icon?: Icon;
	needsSelection?: boolean;
	/** Runs it when Monaco has no editor action by this id (its clipboard entries are global commands). */
	run?: (editor: Editor) => void | Promise<void>;
};

type Context = { available: Set<string>; selection: boolean };

export type EditorMenuProps = {
	editor: () => Editor | undefined;
	ref: (element: HTMLDivElement) => void;
	class: string;
};

// Monaco's own menu, in the same order and groups, run through the editor.
const GROUPS: EditorAction[][] = [
	[
		{
			id: 'editor.action.quickOutline',
			label: 'Go to symbol',
			keys: 'Mod+Shift+O',
			icon: TocIcon,
		},
		{
			id: 'editor.action.changeAll',
			label: 'Change all occurrences',
			keys: 'Mod+F2',
			icon: PencilIcon,
		},
		{
			id: 'editor.action.formatDocument',
			label: 'Format document',
			keys: 'Alt+Shift+F',
			icon: WandIcon,
		},
	],
	[
		{
			id: 'editor.action.clipboardCutAction',
			label: 'Cut',
			keys: 'Mod+X',
			needsSelection: true,
			run: () => void document.execCommand('cut'),
		},
		{
			id: 'editor.action.clipboardCopyAction',
			label: 'Copy',
			keys: 'Mod+C',
			icon: CopyIcon,
			needsSelection: true,
			run: () => void document.execCommand('copy'),
		},
		{
			id: 'editor.action.clipboardPasteAction',
			label: 'Paste',
			keys: 'Mod+V',
			icon: ClipboardIcon,
			run: paste,
		},
	],
	[
		{
			id: 'editor.action.quickCommand',
			label: 'Command palette',
			keys: 'F1',
			icon: TerminalIcon,
		},
	],
];

const EMPTY: Context = { available: new Set(), selection: false };

// Pages can't paste through execCommand; read the clipboard and hand Monaco the text, as its own paste does.
async function paste(editor: Editor) {
	const text = await navigator.clipboard.readText();

	editor.trigger('contextmenu', 'paste', {
		text,
		pasteOnNewLine: false,
		multicursorText: null,
		mode: null,
	});
}

function supported(editor: Editor, action: EditorAction) {
	if (action.run === paste) {
		return typeof navigator.clipboard?.readText === 'function';
	}

	return action.run ? true : !!editor.getAction(action.id)?.isSupported();
}

/**
 * The editor's area with the site's right-click menu in place of Monaco's: right-click, long press,
 * Shift+F10 or the menu key open it at the pointer or the caret.
 * @param props The editor once it loads, and the class and ref for the area Monaco mounts in.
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
				.filter((action) => supported(editor, action))
				.map((action) => action.id),
		);
		const selection = (editor.getSelections() ?? []).some((range) => !range.isEmpty());

		setContext({ available, selection });
	}

	function shown(group: EditorAction[]) {
		return group.filter((action) => context().available.has(action.id));
	}

	function groups() {
		return GROUPS.map(shown).filter((group) => group.length > 0);
	}

	// The menu hands focus back to the editor first, so actions that need text focus (the clipboard) run.
	function run(action: EditorAction) {
		const editor = props.editor();

		if (!editor) {
			return;
		}

		setTimeout(() => {
			editor.focus();

			if (action.run) {
				void action.run(editor);
			} else {
				void editor.getAction(action.id)?.run();
			}
		}, 0);
	}

	function input() {
		return area.querySelector<HTMLElement>('textarea, .native-edit-context');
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
			</MenuContent>
		</Menu>
	);
}
