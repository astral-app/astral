import type * as SoundsVoice from './sounds-voice.gen';

export type Sound = { voice: SoundsVoice.Voice; tune: Tune; pitch: number; length: number; brightness: number; echo: number; slide: number };

export type SoundRequest = { sound: Sound; event: string };

export type Tune = 'Single' | 'Rise' | 'Fall' | 'Bounce' | 'Chord';
