import { For, Show } from 'solid-js';

import type { Session } from '~/studio/session';
import { MAIN_FILE, pathsOf } from '~/studio/workspace/plugin-files';
import type { Workspace } from '~/studio/workspace/workspace';

type FileTabsProps = { session: Session; workspace: Workspace };

/**
 * A tab for each file of the open plugin, with ways to add, rename and delete them.
 * @param props The session holding the files, and the workspace that asks for names.
 * @returns The tabs.
 */
export function FileTabs(props: FileTabsProps) {
	return (
		<nav class='file-tabs' aria-label='Files'>
			<For each={pathsOf(props.session.files)}>
				{(path) => (
					<span class={['file-tab', { active: props.session.openPath === path }]}>
						<button
							type='button'
							title={path === MAIN_FILE ? undefined : 'Double-click to rename'}
							aria-current={props.session.openPath === path ? 'true' : undefined}
							onClick={() => (props.session.openPath = path)}
							onDblClick={() => void props.workspace.renameFile(path)}
						>
							{path}
						</button>
						<Show when={path !== MAIN_FILE && props.session.openPath === path}>
							<button
								type='button'
								aria-label={`Delete ${path}`}
								onClick={() => void props.workspace.removeFile(path)}
							>
								×
							</button>
						</Show>
					</span>
				)}
			</For>
			<button
				type='button'
				class='file-tab'
				aria-label='New file'
				onClick={() => void props.workspace.addFile()}
			>
				+
			</button>
		</nav>
	);
}
