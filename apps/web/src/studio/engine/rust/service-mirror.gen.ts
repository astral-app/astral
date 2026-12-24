export type Group = { name: string; position: number };

export type Person = { name: string; avatar: string | null; color: string | null; bot: boolean; tag: ServerTag | null; decoration: string | null; styled: boolean; verified: boolean; nameplate: string | null; username: string; banner: string | null; accent: string | null; group: Group | null };

export type Profile = Person;

export type ServerTag = { name: string; badge: string | null };
