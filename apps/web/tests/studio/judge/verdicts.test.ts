import { expect, test } from 'bun:test';

import type { Interruption } from '~/studio/engine/rust/phone-judge-day.gen';
import { catchUpVerdicts } from '~/studio/judge/catch-up';
import { dayParts, dayVerdicts, spacedOut } from '~/studio/judge/day';
import { deadTapVerdicts } from '~/studio/judge/dead-taps';
import { draftVerdicts } from '~/studio/judge/drafts';
import { lookAlikeVerdicts } from '~/studio/judge/look-alike';
import { modeVerdicts } from '~/studio/judge/modes';
import { oldInformationVerdicts } from '~/studio/judge/old-information';

const PLUGIN = 'studio.badge';
const SOURCE = 'local a = 1\nastral.ui.insert({}, a)\nlocal key = "quiet"\n';
const MINUTE_MS = 60_000;

test('extra swipes are told with the line that costs them, and none without them', () => {
	const caught = {
		messages: 100,
		swipes: 14,
		swipes_before: 11,
		shown: 7,
		shown_before: 9,
		taller: [
			{ addon: PLUGIN, call: 'ui.insert', offset: 12, points: 18, messages: 100, nodes: [] },
		],
	};
	const [verdict] = catchUpVerdicts(caught, SOURCE, PLUGIN);

	expect(verdict).toMatchObject({
		title: 'Catching up: 14 swipes instead of 11, because this adds 18 points to each message',
		soft: false,
		line: 2,
	});
	expect(catchUpVerdicts({ ...caught, swipes: 11 }, SOURCE, PLUGIN)).toEqual([]);
});

test('two names in one colour are shown side by side, and only for this addon', () => {
	const pair = {
		addon: PLUGIN,
		call: 'ui.patch studio.badge:2',
		offset: null,
		names: ['Mara', 'Theo'] as [string, string],
		colors: [0xffff0000, 0xfffe0101] as [number, number],
		fills: false,
		nodes: [4, 5] as [number, number],
	};

	expect(lookAlikeVerdicts([pair], SOURCE, PLUGIN)).toMatchObject([
		{ title: 'Mara and Theo look the same here', line: 2, samples: [{ color: '#ff0000' }, {}] },
	]);
	expect(lookAlikeVerdicts([pair], SOURCE, 'studio.other')).toEqual([]);
});

test('an old part is told with what made it old and the refresh that was missing', () => {
	const old = {
		element: 'message.content:~1',
		property: 'text',
		shows: '0 new',
		drawn_again: '1 new',
		offset: 12,
		deeds: [{ kind: 'say' as const, text: 'hi' }],
		changes_each_time: false,
		remedy: { kind: 'only' as const, target: 'element' as const, value: 'message.content:' },
	};
	const [verdict] = oldInformationVerdicts([old], SOURCE);

	expect(verdict).toMatchObject({ soft: false, line: 2 });
	expect(verdict.title).toStartWith('message.content:~1 is out of date after: ');
	expect(verdict.detail).toContain('astral.ui.refresh({ element = "message.content:" })');

	const [changing] = oldInformationVerdicts(
		[{ ...old, changes_each_time: true, remedy: null }],
		SOURCE,
	);

	expect(changing).toMatchObject({
		title: 'message.content:~1 changes every time it is drawn',
		soft: true,
	});
});

test('a button that sends twice comes before one that only looks dead', () => {
	const sent = [{ method: 'POST', address: 'https://example.com/a', body: null }];
	const tap = {
		label: 'Post',
		deeds: [{ kind: 'press' as const, label: 'Post', after: 0, hold: false }],
		offset: null,
		line: 'studio.badge:2',
		waited_ms: 1000,
		sent,
		repeated: [],
	};
	const verdicts = deadTapVerdicts([tap, { ...tap, label: 'Review', repeated: sent }], SOURCE);

	expect(verdicts.map(({ title }) => title)).toEqual([
		'Review: no sign for 1 s. A second tap sent it again',
		'Post: no sign for 1 s.',
	]);
	expect(verdicts.map(({ soft, line, replay }) => [soft, line, replay?.length])).toEqual([
		[false, 2, 2],
		[true, 2, 1],
	]);
});

test('an unseen setting names both requests and its line', () => {
	const [verdict] = modeVerdicts(
		[
			{
				key: 'quiet',
				usual: false,
				value: true,
				with: null,
				action: 'type',
				sent_usually: [{ method: 'POST', address: '/typing', body: null }],
				sent: [],
			},
		],
		SOURCE,
	);

	expect(verdict).toMatchObject({
		title: 'Nobody can see that quiet is true',
		detail: 'The chat looks the same, but typing sent nothing instead of POST /typing.',
		line: 3,
	});
	expect(verdict?.remedies?.[0]?.source).toContain('astral.ui.composer_button');
});

test('only a field that lost its text is told', () => {
	const field = (kept: boolean | null) => ({
		label: 'Note',
		deeds: [],
		offset: 12,
		outcomes: [
			{ interruption: 'swiped' as const, kept },
			{ interruption: 'called' as const, kept: null },
		],
	});

	expect(draftVerdicts([field(true), field(null)], SOURCE)).toEqual([]);
	expect(draftVerdicts([field(false)], SOURCE)).toMatchObject([
		{
			title: 'Note loses half-written text in 1 of 2 cases',
			line: 2,
			table: [
				{ name: 'Swiped away', value: 'lost' },
				{ name: 'A call', value: 'cannot happen' },
			],
		},
	]);
});

function buzz(minute: number, person: string): Interruption {
	return { at_ms: minute * MINUTE_MS, way: 'buzz', line: 'studio.badge:2', person };
}

test('a flood names its time, line and person, and spacing it out ends it', () => {
	const evening = 20 * 60 + 10;
	const day = Array.from({ length: 14 }, (_, at) =>
		buzz(evening + at / 2, at < 11 ? 'Mara' : 'Theo'),
	);

	expect(dayVerdicts(day)).toMatchObject([
		{ title: 'Flood at 20:10: 14 buzzes, all from line 2, 11 about Mara', line: 2 },
	]);
	expect(dayParts(day)[121]).toBe(14);
	expect(spacedOut(day, 5).map(({ person }) => person)).toEqual(['Mara', 'Mara', 'Theo']);
	expect(dayVerdicts(spacedOut(day, 5))).toEqual([]);
	expect(spacedOut(day, 0)).toEqual(day);
});
