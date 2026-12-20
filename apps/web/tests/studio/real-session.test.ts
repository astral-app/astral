import { describe, expect, test } from 'bun:test';

import { realSession, replaySteps, timedPresses } from '~/studio/real-session';

const dispatch = (after: number, type: string) => ({ after, type, data: { id: type } });

describe('real sessions', () => {
	test('keeps only timed presses, oldest first', () => {
		expect(
			timedPresses({
				presses: [
					{ after: 900, identifier: 'nav.back' },
					{ identifier: 'untimed' },
					{ after: 100, identifier: 'chat-input' },
				],
			}),
		).toEqual([
			{ after: 100, identifier: 'chat-input' },
			{ after: 900, identifier: 'nav.back' },
		]);
		expect(timedPresses(null)).toEqual([]);
	});

	test('joins the gateway recording and the presses, or nothing when both are empty', () => {
		const session = realSession([dispatch(50, 'TYPING_START')], {
			presses: [{ after: 10, identifier: 'chat-input' }],
		});

		expect(session?.dispatches.map(({ type }) => type)).toEqual(['TYPING_START']);
		expect(session?.presses).toEqual([{ after: 10, identifier: 'chat-input' }]);
		expect(realSession([], { presses: [] })).toBeUndefined();
		expect(realSession('not a recording', { presses: [] })).toBeUndefined();
	});

	test('puts dispatches and presses on one timeline, a dispatch first at the same moment', () => {
		const steps = replaySteps({
			dispatches: [dispatch(200, 'MESSAGE_CREATE'), dispatch(0, 'TYPING_START')],
			presses: [
				{ after: 200, identifier: 'message-row' },
				{ after: 50, identifier: 'chat-input' },
			],
		});

		expect(
			steps.map((step) => (step.kind === 'gateway' ? step.dispatch.type : step.identifier)),
		).toEqual(['TYPING_START', 'chat-input', 'MESSAGE_CREATE', 'message-row']);
	});
});
