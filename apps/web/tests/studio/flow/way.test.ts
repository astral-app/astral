import { expect, test } from 'bun:test';

import { openStudio } from '../open-studio';

await openStudio();

const { readFlow } = await import('~/studio/flow/engine');
const { autoLayout } = await import('~/studio/flow/scene');
const { checkText, lightUp, stepStory } = await import('~/studio/flow/way');

const SOURCE = `astral.events.on(astral.Event.Message, fn(message)
	local author = message.author
	if author.bot == true then
		astral.ui.toast('a bot')
	elseif author.id == '7' then
		astral.ui.toast('me')
		return
	end
	astral.ui.toast('done')
end)`;

const at = (text: string) => SOURCE.indexOf(text);
const flow = readFlow(SOURCE);
const scene = autoLayout(flow, 'Plugin');
const handler = flow.lanes.flatMap((lane) => lane.branches).find(({ steps }) => steps.length === 3);
const check = (text: string, line: number, side: boolean, left: string, right: string) => ({
	at: at(text),
	line,
	yes: Number(side),
	no: Number(!side),
	value: String(side),
	compared: [{ text, left, right }],
});
const walk = {
	ran: ['local author', 'if author', "astral.ui.toast('me')", 'return'].map((text) => ({
		at: at(text),
		runs: 1,
	})),
	checked: [
		check('author.bot == true', 3, false, 'nil', 'true'),
		check("author.id == '7'", 5, true, '"7"', '"7"'),
	],
	values: [{ line: 2, values: [{ name: 'author', value: '{ id = "7" }' }] }],
	error: null,
};

test('steps know where they stand, also several on one line', () => {
	const [first, second] = readFlow('local a = 1; local b = 2').lanes[0].branches[0].steps;

	expect([first.at, second.at]).toEqual([0, 13]);
	expect([first.lines, second.lines]).toEqual([
		[1, 1],
		[1, 1],
	]);
	expect(handler?.steps[1].checks).toEqual([at('author.bot == true'), at("author.id == '7'")]);
});

test('the way of an event is lit and the branch it did not take is marked', () => {
	const lit = lightUp(flow, scene, walk);
	const steps = handler?.steps ?? [];
	const part = (pointer: string) => lit.nodes.get(`step|${pointer}`)?.part;
	const edgeInto = (pointer: string) => {
		const edge = scene.edges.find(({ to }) => to === `step|${pointer}`);

		return lit.edges.get(edge?.key ?? '');
	};
	const [bot, mine] = steps[1].branches;

	expect(lit.nodes.get(`start|${handler?.block}`)?.part).toBe('ran');
	expect(steps.map(({ pointer }) => part(pointer))).toEqual(['ran', 'ran', 'idle']);
	expect(edgeInto(bot.steps[0].pointer)).toBe('skipped');
	expect(edgeInto(mine.steps[0].pointer)).toBe('ran');
	expect(lit.nodes.get(`join|${steps[1].pointer}`)?.part).toBe('idle');
	expect(lit.nodes.get(`step|${steps[1].pointer}`)?.notes).toEqual([
		'no: nil and true',
		'yes: "7" and "7"',
	]);
	expect(lit.nodes.get(`step|${steps[0].pointer}`)?.notes).toEqual(['author = { id = "7" }']);
});

test('a step tells what happened to it', () => {
	const steps = handler?.steps ?? [];

	expect(stepStory(steps[2], walk)).toEqual(['It did not run.']);
	expect(stepStory(steps[1], walk)).toContain('Line 3: no: nil and true');
	expect(checkText({ ...walk.checked[0], yes: 2, no: 1, compared: [], value: 'nil' })).toBe(
		'yes 2×, no 1×: nil',
	);
});
