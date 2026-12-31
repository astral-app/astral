export type Beside = { 'button': Button } | { 'picture': Picture };

export type BotContainer = { color?: string | null; is_spoiler?: boolean; parts?: Array<BotPart> };

export type BotMenu = { id?: string; kind?: number; placeholder?: string; options?: Array<ChoiceOption>; picked?: Array<string>; least?: number; most?: number; disabled?: boolean };

export type BotPart = { 'controls': ControlRow } | { 'words': string } | { 'section': BotSection } | { 'pictures': Array<MediaItem> } | { 'file': File } | { 'divider': Divider } | { 'container': BotContainer };

export type BotSection = { texts?: Array<string>; beside?: Beside | null };

export type Button = { id?: string; label?: string; style?: number; url?: string | null; icon?: string; disabled?: boolean };

export type Channel = { id?: string; name?: string; kind?: string; parent?: string | null; topic?: string | null; writable?: boolean; tags?: Array<Tag>; private?: boolean; unread?: boolean; mentions?: number; muted?: boolean };

export type ChoiceOption = { id?: string; name?: string; icon?: string; detail?: string };

export type ControlRow = { buttons?: Array<Button>; menu?: BotMenu | null };

export type Direct = { people?: Array<string>; unread?: boolean } & Channel;

export type Divider = { is_drawn?: boolean; is_large?: boolean };

export type Embed = { kind?: string; url?: string | null; provider?: string | null; author?: string | null; author_icon?: string | null; title?: string | null; description?: string | null; color?: string | null; fields?: Array<EmbedField>; footer?: string | null; footer_icon?: string | null; sent_ms?: number | null; image?: Picture | null; thumbnail?: Picture | null; video?: Picture | null };

export type EmbedField = { name?: string; value?: string; inline?: boolean };

export type File = { name: string; bytes: number };

export type Friend = { id?: string; since_ms?: number };

export type Group = { name?: string; position?: number };

export type InVoice = { id?: string; muted?: boolean; deafened?: boolean; live?: boolean };

export type MediaItem = { picture?: Picture; is_video?: boolean };

export type Message = { id?: string; unsent?: Unsent | null; thinking?: boolean; whispered?: boolean; used?: Used | null; parts?: Array<BotPart>; author?: string; edited?: boolean; joined?: boolean; pinned?: boolean; forwarded?: boolean; notice?: Notice | null; content?: string; reply?: Reply | null; images?: Array<Picture>; videos?: Array<Picture>; files?: Array<File>; voice?: Voice | null; poll?: Poll | null; embeds?: Array<Embed>; stickers?: Array<Sticker>; reactions?: Array<Reaction> };

export type Notice = 'boost' | { 'pin': string } | { 'thread': [string, string] } | { 'poll': [string, string, string] } | { 'call': { missed: boolean; minutes?: number | null } };

export type Person = { name?: string; avatar?: string | null; color?: string | null; bot?: boolean; tag?: ServerTag | null; decoration?: string | null; styled?: boolean; verified?: boolean; nameplate?: string | null; username?: string; banner?: string | null; accent?: string | null; group?: Group | null; shade?: number; roles?: Array<string>; doing?: string | null };

export type Picture = { url?: string; width?: number; height?: number; described?: boolean; spoiler?: boolean };

export type Poll = { question?: string; answers?: Array<PollAnswer>; takes_several?: boolean; ends_ms?: number; is_closed?: boolean };

export type PollAnswer = { id?: number; text?: string; icon?: string; votes?: number; percent?: number; voted?: boolean };

export type Reaction = { mine?: boolean; emoji?: string; image?: string | null; count?: number };

export type Reply = { of?: string; author?: string; content?: string; media?: boolean; pictured?: boolean; pinged?: boolean };

export type Role = { name?: string; color?: string | null; position?: number; holders?: number };

export type Server = { name?: string; icon?: string | null; members?: number; online?: number; community?: boolean; boost_tier?: number | null; about?: string | null; allowed?: number; rank?: number };

export type ServerTag = { name?: string; badge?: string | null };

export type Snapshot = { server?: Server; channels?: Array<Channel>; people?: Record<string, Person>; roles?: Record<string, Role>; messages?: Record<string, Array<Message>>; complete?: Array<string>; loaded?: Record<string, number> | null; threads?: Array<Thread>; me?: string; directs?: Array<Direct>; contacts?: Record<string, Person>; friends?: Array<Friend>; requests?: Array<Friend>; voices?: Record<string, Array<InVoice>>; statuses?: Record<string, string> };

export type Sticker = { id?: string; name?: string; format_type?: number };

export type Tag = { id?: string; name?: string; emoji?: string | null; image?: string | null };

export type Thread = { owner?: string; count?: number; pinned?: boolean; locked?: boolean; archived?: boolean; followed?: boolean; applied?: Array<string> } & Channel;

export type Unsent = 'sending' | 'failed';

export type Used = { person?: string; command?: string };

export type Voice = { url?: string; seconds?: number; levels?: Array<number> };
