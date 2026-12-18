import './studio.css';
import './chrome.css';

import { onSettled } from 'solid-js';

import { PhoneStage } from './popout';
import { Session, fetchText } from './session';
import { Studio } from './studio';
import { Workspace } from './workspace/workspace';

const EDITOR_DISK = 'editor';
const SOURCE_MESSAGE = 'astral.source';

/**
 * Reads the addon source an editor that frames the phone sends it, as the VS Code panel does on every edit.
 * @param event A message the page received.
 * @param parent The window framing the page.
 * @returns The source, or undefined when the message is not one.
 */
export function editorSource(event: MessageEvent<unknown>, parent: Window): string | undefined {
	const data = event.data;

	if (event.source !== parent || parent === window || !data || typeof data !== 'object') {
		return undefined;
	}

	const { kind, source } = data as { kind?: unknown; source?: unknown };

	return kind === SOURCE_MESSAGE && typeof source === 'string' ? source : undefined;
}

/**
 * The simulator alone, filling a phone's browser or an editor's panel: the addon from the link's `#p=` runs on it,
 * and an editor framing it can send newer source.
 * @returns The phone.
 */
export function PhoneApp() {
	const session = new Session();
	const studio = new Studio();
	const workspace = new Workspace(session, studio);

	function takeSource(event: MessageEvent<unknown>) {
		const source = editorSource(event, window.parent);

		if (source !== undefined) {
			session.open(source, {}, session.authors, EDITOR_DISK);
		}
	}

	onSettled(() => {
		document.body.classList.add('pp-body');
		window.addEventListener('message', takeSource);
		void session.load();
		void workspace.start();
		void studio.load(fetchText);

		return () => {
			window.removeEventListener('message', takeSource);
			document.body.classList.remove('pp-body');
		};
	});

	return <PhoneStage window={window} session={session} studio={studio} />;
}
