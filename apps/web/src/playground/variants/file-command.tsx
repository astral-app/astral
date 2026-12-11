import './file-command.css';

import {
	Command,
	CommandEmpty,
	CommandGroup,
	CommandGroupLabel,
	CommandInput,
	CommandItem,
	CommandItemText,
	CommandList,
} from '@ui-sdk/solid/command';
import { For, createMemo } from 'solid-js';

import type { Workspace } from '~/playground/workspace/workspace';

import { draftKind, fileEntries, importFiles, newPlugin, type FileEntry } from './files';

type FileCommandProps = { workspace: Workspace; done: () => void };
type Folder = { name: string; files: FileEntry[] };
type FileAction = { id: string; label: string; run: () => void };

/**
 * A searchable list of every plugin, grouped by collection, with new and import at the end.
 * Variants 2 and 3 show it in a popover and a palette.
 * @param props The workspace, and what to do once something is picked.
 * @returns The list.
 */
export function FileCommand(props: FileCommandProps) {
	const folders = createMemo<Folder[]>(() => {
		const groups = new Map<string, FileEntry[]>();

		for (const entry of fileEntries(props.workspace)) {
			groups.set(entry.folder, [...(groups.get(entry.folder) ?? []), entry]);
		}

		for (const collection of props.workspace.collections.collections) {
			if (!groups.has(collection.name)) {
				groups.set(collection.name, []);
			}
		}

		return [...groups].map(([name, files]) => ({ name, files }));
	});
	const actions: FileAction[] = [
		{ id: 'new-plugin', label: 'New plugin…', run: () => newPlugin(props.workspace) },
		{
			id: 'new-collection',
			label: 'New collection…',
			run: () => void props.workspace.newCollection(),
		},
		{ id: 'import', label: 'Import .zip or .lua…', run: () => importFiles(props.workspace) },
	];

	function act(value: string) {
		const file = fileEntries(props.workspace).find((entry) => entry.id === value);
		const action = actions.find((entry) => entry.id === value);

		props.done();
		// Let the surface close first, so a dialog the pick opens gets focus.
		setTimeout(() => (file ? file.open() : action?.run()), 0);
	}

	return (
		<Command class='fc' onAction={(value) => act(value)}>
			<CommandInput class='fc-input' aria-label='Find a plugin' placeholder='Find a plugin' />
			<CommandList class='fc-list'>
				<For each={folders()}>
					{(folder) => (
						<CommandGroup>
							<CommandGroupLabel class='fc-label'>
								{folder.name || draftKind(props.workspace)}
							</CommandGroupLabel>
							<For each={folder.files} fallback={<p class='fc-empty-line'>Empty</p>}>
								{(file) => (
									<CommandItem
										class='fc-item'
										data-active={file.active ? '' : undefined}
										value={file.id}
										label={file.name}
										keywords={[folder.name]}
									>
										<CommandItemText />
									</CommandItem>
								)}
							</For>
						</CommandGroup>
					)}
				</For>
				<CommandGroup>
					<CommandGroupLabel class='fc-label'>Actions</CommandGroupLabel>
					<For each={actions}>
						{(action) => (
							<CommandItem class='fc-item' value={action.id} label={action.label}>
								<CommandItemText />
							</CommandItem>
						)}
					</For>
				</CommandGroup>
			</CommandList>
			<CommandEmpty class='fc-empty'>No plugins found.</CommandEmpty>
		</Command>
	);
}
