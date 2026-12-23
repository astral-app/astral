export type Group = { name: string; items: Array<Item> };

export type Item = { title: string; description: string; lua: string; trigger: boolean; custom: boolean };
