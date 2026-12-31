import { expect, test } from 'bun:test';

import type { ObjectField } from '~/studio/engine/rust/world-objects.gen';
import { colorText, fieldText, readField, withRole } from '~/studio/objects/object-values';

function field(changes: Partial<ObjectField>): ObjectField {
	return {
		name: 'topic',
		holds: 'text',
		value: null,
		present: true,
		nullable: true,
		optional: false,
		locked: null,
		choices: [],
		...changes,
	};
}

test('a field without a value shows nothing', () => {
	expect(fieldText(field({}))).toBe('');
});

test('a colour keeps its zeros and reads back as the same number', () => {
	const color = field({ name: 'color', holds: 'color', value: 0x00ff7f });

	expect(colorText(color.value)).toBe('#00ff7f');
	expect(readField(color, '#00ff7f')).toBe(0x00ff7f);
});

test('text that is no number or no JSON names its field', () => {
	expect(() => readField(field({ name: 'position', holds: 'number' }), 'two')).toThrow(
		'position must be a number',
	);
	expect(() => readField(field({ name: 'embeds', holds: 'list' }), '[')).toThrow(
		'embeds is not valid JSON',
	);
});

test('a role is put on once and taken off', () => {
	expect(withRole(['1'], '1', true)).toEqual(['1']);
	expect(withRole(['1'], '2', true)).toEqual(['1', '2']);
	expect(withRole(['1', '2'], '1', false)).toEqual(['2']);
});
