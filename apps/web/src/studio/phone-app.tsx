import './studio.css';
import './chrome.css';

import { onSettled } from 'solid-js';

import { askForSource, editorSource } from './editor-source';
import { PhoneStage } from './popout';
import { Session, fetchText } from './session';
import { Studio } from './studio';
import { editorDisk, Workspace } from './workspace/workspace';

/**
 * The simulator alone, filling a phone's browser or an editor's panel: the addon from the link's `#p=` runs on it,
 * and an editor framing it can send newer source.
 * @returns The phone.
 */
export function PhoneApp() {
	const session = new Session();
	const studio = new Studio();
	const workspace = new Workspace(session, studio, window.parent !== window);

	function takeSource(event: MessageEvent<unknown>) {
		const sent = editorSource(event, window.parent);

		if (sent) {
			const title = sent.title || (workspace.draft ?? '');

			session.open(
				sent.source,
				{},
				session.authors,
				editorDisk(title),
				sent.files,
				{},
				sent.media,
			);
		}
	}

	onSettled(() => {
		document.body.classList.add('pp-body');
		window.addEventListener('message', takeSource);
		askForSource(window.parent);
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
