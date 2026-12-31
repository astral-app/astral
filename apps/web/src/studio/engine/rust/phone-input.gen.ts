import type * as PhoneSimulatorConnection from './phone-simulator-connection.gen';

export type Input = { kind: 'tap'; nodes: Array<number> } | { kind: 'link'; node: number; link: string; text: string } | { kind: 'hold'; nodes: Array<number> } | { kind: 'row'; nodes: Array<number>; twice: boolean } | { kind: 'type'; node: number; text: string } | { kind: 'submit'; node: number } | { kind: 'slide'; node: number; value: number } | { kind: 'touch'; area: TouchedArea; fingers: Array<TouchedFinger> } | { kind: 'dismiss'; node: number } | { kind: 'back' } | { kind: 'reply'; message: string } | { kind: 'scrolled'; away: boolean; past_new: boolean; top?: string | null; bottom?: string | null } | { kind: 'page'; node: number; page: number } | { kind: 'open'; route: string } | { kind: 'capture'; cut: number } | { kind: 'network'; mode: PhoneSimulatorConnection.Network } | { kind: 'busy'; on: boolean } | { kind: 'account'; second: boolean } | { kind: 'motion'; reduced: boolean } | { kind: 'theme'; theme: string; choice?: string | null } | { kind: 'system'; event: string };

export type TouchPhase = 'down' | 'move' | 'up';

export type TouchedArea = { identifier: string; width: number; height: number };

export type TouchedFinger = { id: number; phase: TouchPhase; x: number; y: number };
