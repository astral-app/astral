export type Range = { value: number; steps: number };

export type Role = 'alert' | 'button' | 'checkbox' | 'dialog' | 'group' | 'heading' | 'img' | 'link' | 'menu' | 'menuitem' | 'progressbar' | 'radio' | 'radiogroup' | 'slider' | 'switch' | 'tab' | 'tablist' | 'toolbar';

export type Said = { role?: Role; name?: string; hint?: string; hidden?: boolean; checked?: boolean; selected?: boolean; disabled?: boolean; expanded?: boolean; busy?: boolean; slider?: Range; stop?: boolean; order?: number };

export type Spoken = Record<string, Said>;
