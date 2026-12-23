import type * as TextLabel from './text-label.gen';

export type PackFont = { family?: string | null };

export type WrapRequest = { label: TextLabel.Label; width: number; right_to_left?: boolean };
