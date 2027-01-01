import { expect, test } from 'bun:test';

import { phoneTestFiles, ruleFiles, testFiles } from '~/studio/testing/test-files';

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

test('only the phone tests that state a rule are for the bug finder', () => {
	const files = {
		'tests/phone/rules.lua': 'phone.always("one", || -> true)',
		'tests/phone/send-test.lua': 'phone.send("hi")',
		'tests/rules.lua': 'phone.soon("one", || -> true)',
	};

	expect(ruleFiles(files).map(({ file }) => file)).toEqual(['tests/phone/rules.lua']);
});
