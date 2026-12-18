import './studio.css';
import './chrome.css';

import { onSettled } from 'solid-js';

import { PhoneStage } from './popout';
import { Session, fetchText } from './session';
import { Studio } from './studio';
import { Workspace } from './workspace/workspace';

/**
 * The simulator alone, filling a phone's browser: the addon from the link's `#p=` runs on it.
 * @returns The phone.
 */
export function PhoneApp() {
	const session = new Session();
	const studio = new Studio();
	const workspace = new Workspace(session, studio);

	onSettled(() => {
		document.body.classList.add('pp-body');
		void session.load();
		void workspace.start();
		void studio.load(fetchText);

		return () => document.body.classList.remove('pp-body');
	});

	return <PhoneStage window={window} session={session} studio={studio} />;
}
