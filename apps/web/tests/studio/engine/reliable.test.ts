import { afterEach, expect, spyOn, test } from 'bun:test';

import type { Pluto } from '~/studio/engine/pluto';
import { EngineCrash, ReliableEngine } from '~/studio/engine/reliable';

const errors = spyOn(console, 'error').mockImplementation(() => undefined);

afterEach(() => void errors.mockClear());

type Behaviour = (input: string) => string;

async function reliable(behaviours: Behaviour[]) {
	const made: { known: string[] }[] = [];
	const engine = new ReliableEngine(
		async (print) => {
			const behaviour = behaviours[Math.min(made.length, behaviours.length - 1)];
			const own = { known: [] as string[], broken: false };

			made.push(own);

			const tool = (_: string, input: string) => {
				if (own.broken) {
					throw new Error('a crashed engine was used again');
				}

				own.known.push(input);

				try {
					return behaviour(input);
				} catch (error) {
					own.broken = error instanceof WebAssembly.RuntimeError;
					print("thread '<unnamed>' panicked at lists.rs:1:");
					print('capacity overflow');
					throw error;
				}
			};

			return { tool } as unknown as Pluto;
		},
		() => undefined,
	);
	const run = (input: string) =>
		engine.run(
			'flow_read',
			() => input,
			(pluto) => pluto.tool('format', input),
		);

	await engine.start();
	await Bun.sleep(0);

	return { engine, made, run };
}

function trap(): never {
	throw new WebAssembly.RuntimeError('unreachable');
}

test('a call that crashes a worn-out engine is repeated in a fresh one that knows the open files', async () => {
	const { engine, made, run } = await reliable([
		(input) => (input === 'again' ? trap() : input),
		(input) => input,
	]);

	engine.onReplaced(() => void run('open file'));
	expect(run('first')).toBe('first');
	expect(run('again')).toBe('again');
	expect(made[1].known).toEqual(['open file', 'again']);
	expect(run('later')).toBe('later');
});

test('a call that crashes every engine names the real reason and its input', async () => {
	const { run } = await reliable([(input) => (input === 'bad' ? trap() : input)]);
	let crash: unknown;

	try {
		run('bad');
	} catch (error) {
		crash = error;
	}

	expect(crash).toBeInstanceOf(EngineCrash);
	expect((crash as EngineCrash).message).toContain('capacity overflow');
	expect((crash as EngineCrash).message).toContain('flow_read');
	expect((crash as EngineCrash).input).toBe('bad');

	await Bun.sleep(1);
	expect(run('good')).toBe('good');
});

test('an ordinary failure keeps the engine', async () => {
	const { made, run } = await reliable([
		() => {
			throw new Error('unknown tool');
		},
	]);

	expect(() => run('x')).toThrow('unknown tool');
	expect(() => run('x')).toThrow('unknown tool');
	expect(made[0].known).toHaveLength(2);
});

test('an open file that crashes the engine is not opened again and again', async () => {
	const { engine, made, run } = await reliable([(input) => (input === 'bad' ? trap() : input)]);

	engine.onReplaced(() => void run('bad'));
	expect(() => run('bad')).toThrow(EngineCrash);
	await Bun.sleep(20);
	expect(run('good')).toBe('good');
	expect(made.length).toBeLessThan(7);
});

test('after a call that always crashes, the next one works at once and knows the open files', async () => {
	const { engine, made, run } = await reliable([(input) => (input === 'bad' ? trap() : input)]);

	await Bun.sleep(1);
	engine.onReplaced(() => void run('open file'));
	expect(() => run('bad')).toThrow(EngineCrash);
	expect(run('good')).toBe('good');
	expect(made[2].known).toEqual(['open file', 'good']);
});
