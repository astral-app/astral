import type * as WorldObjects from './world-objects.gen';

export type ObjectChange = { place: WorldObjects.ObjectPlace; field: string; change: WorldObjects.FieldChange };
