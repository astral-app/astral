import { expect, test } from 'bun:test';

import { phoneTestFiles, testFiles } from '~/studio/testing/test-files';

const FILES = {
	'main.lua': '',
	'tests/b-test.lua': '',
	'tests/a-test.lua': '',
	'tests/phone/send-test.lua': '',
	'tests/phone/notes.md': '',
};

test('tests with mocks and tests on a phone are listed apart', () => {
	expect(testFiles(FILES)).toEqual(['tests/a-test.lua', 'tests/b-test.lua']);
	expect(phoneTestFiles(FILES)).toEqual(['tests/phone/send-test.lua']);
});
