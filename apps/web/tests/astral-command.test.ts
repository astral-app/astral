import { expect, test } from 'bun:test';

import { astralCommand } from '../build/astral-command';

test('uses the built CLI when it is named', () => {
	expect(astralCommand({ ASTRAL_CLI: 'astral', CI: 'true' })).toEqual(['astral']);
});

test('goes through Whizzler on a developer’s computer', () => {
	expect(astralCommand({})).toEqual(['whizzler', 'astral']);
});

test('refuses to compile the CLI again in CI', () => {
	expect(() => astralCommand({ CI: 'true' })).toThrow('ASTRAL_CLI');
});
