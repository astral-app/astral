import { describe, expect, test } from 'bun:test';
import { join } from 'node:path';

import {
	adapterCommand,
	adapterEnvironment,
	commandLine,
	deviceErrors,
	insideAstralRepository,
	languageServerCommand,
	usesBundledServer,
} from '../src/command-line';

const repository = join(import.meta.dir, '..', '..', '..');

describe('commandLine', () => {
	test('uses the configured command', () => {
		expect(commandLine('  astral-dev --verbose ', repository)).toEqual([
			'astral-dev',
			'--verbose',
		]);
	});

	test('runs through Whizzler inside the astral repository', () => {
		expect(insideAstralRepository(repository)).toBe(true);
		expect(commandLine('', repository).slice(0, 2)).toEqual(['whizzler', 'run']);
	});

	test('falls back to astral-dev on the PATH', () => {
		expect(commandLine('', '/')).toEqual(['astral-dev']);
		expect(commandLine('', undefined)).toEqual(['astral-dev']);
	});
});

describe('deviceErrors', () => {
	test('reads the last JSON line and drops malformed entries', () => {
		const stdout = 'mbx noise\n[{"file":"/p/main.lua","line":3,"message":"boom"},{"file":1}]\n';

		expect(deviceErrors(stdout)).toEqual([{ file: '/p/main.lua', line: 3, message: 'boom' }]);
		expect(deviceErrors('')).toEqual([]);
	});
});

describe('adapterCommand', () => {
	test('runs the dap command through the same command line', () => {
		expect(adapterCommand('astral-dev', '/')).toEqual({ program: 'astral-dev', args: ['dap'] });
		expect(adapterCommand('', repository).args.at(-1)).toBe('dap');
	});
});

describe('adapterEnvironment', () => {
	test('drops unset variables and adds DEVICE when configured', () => {
		expect(adapterEnvironment({ HOME: '/home', EMPTY: undefined }, '')).toEqual({
			HOME: '/home',
		});
		expect(adapterEnvironment({ HOME: '/home' }, 'android')).toEqual({
			HOME: '/home',
			DEVICE: 'android',
		});
	});
});

describe('languageServerCommand', () => {
	test('runs the lsp command through the same command line', () => {
		expect(languageServerCommand('astral-dev', '/')).toEqual({
			program: 'astral-dev',
			args: ['lsp'],
		});
		expect(languageServerCommand('', repository).args.at(-1)).toBe('lsp');
	});
});

describe('usesBundledServer', () => {
	test('runs the bundled server only without a CLI outside the repository', () => {
		expect(usesBundledServer('', '/')).toBe(true);
		expect(usesBundledServer('', undefined)).toBe(true);
		expect(usesBundledServer('astral-dev', '/')).toBe(false);
		expect(usesBundledServer('', repository)).toBe(false);
	});
});
