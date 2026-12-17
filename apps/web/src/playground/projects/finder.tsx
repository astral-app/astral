import './finder.css';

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
import { For } from 'solid-js';

import { kindOf } from '~/playground/workspace/projects';
import type { Workspace } from '~/playground/workspace/workspace';

import { startActions } from './actions';
import { KindIcon } from './kind-icon';
import { kindEntry } from './kinds';

type FinderProps = { workspace: Workspace; done: () => void };

/**
 * A searchable list of every addon by project, with new and import at the end.
 * @param props The workspace, and what to do once something is picked.
 * @returns The list.
 */
export function Finder(props: FinderProps) {
	const projects = () => props.workspace.projects;

	function act(value: string) {
		const action = startActions(props.workspace).find((entry) => entry.id === value);
		const [project, addon] = value.split(':');

		props.done();
		setTimeout(
			() => (action ? action.run() : void props.workspace.openAddon({ project, addon })),
			0,
		);
	}

	return (
		<Command class='fc' onAction={(value) => act(value)}>
			<CommandInput class='fc-input' aria-label='Find an addon' placeholder='Find an addon' />
			<CommandList class='fc-list'>
				<For each={projects().projects}>
					{(project) => (
						<CommandGroup>
							<CommandGroupLabel class='fc-label'>{project.name}</CommandGroupLabel>
							<For
								each={project.addons}
								fallback={<p class='fc-empty-line'>Empty</p>}
							>
								{(addon) => {
									const kind = () => kindEntry(kindOf(addon));

									return (
										<CommandItem
											class='fc-item'
											data-active={
												projects().open?.addon === addon.id ? '' : undefined
											}
											value={`${project.id}:${addon.id}`}
											label={addon.name}
											keywords={[project.name, kind().label]}
										>
											<KindIcon kind={kindOf(addon)} />
											<CommandItemText />
										</CommandItem>
									);
								}}
							</For>
						</CommandGroup>
					)}
				</For>
				<CommandGroup>
					<CommandGroupLabel class='fc-label'>Actions</CommandGroupLabel>
					<For each={startActions(props.workspace)}>
						{(action) => (
							<CommandItem class='fc-item' value={action.id} label={action.label}>
								<action.icon />
								<CommandItemText />
							</CommandItem>
						)}
					</For>
				</CommandGroup>
			</CommandList>
			<CommandEmpty class='fc-empty'>No addons found.</CommandEmpty>
		</Command>
	);
}
