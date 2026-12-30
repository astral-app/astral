local t = astral.i18n.t
require("lib.server-themes")

local BUTTONS = {
	{ key = "gift", label = "GIFT", default = true, ids = { "composer.gift" } },
	{ key = "voiceMessage", label = "VOICE_MESSAGE", default = false, ids = { "Record Voice Message" } },
	{
		key = "voiceCall",
		label = "VOICE_CALL",
		default = false,
		ids = { "dm.call", "dm-call-button" },
		-- A profile's Call button has no id, only its icon.
		near = { { id = "profile-scroll", nearest = { source = "res://ic_mana_phone_call" }, path = "^^" } },
	},
	{ key = "videoCall", label = "VIDEO_CALL", default = false, ids = { "dm.video" } },
	{ key = "serverBoosts", label = "SERVER_BOOSTS", default = false, ids = { "guild.action:server_boosts" } },
	{
		key = "boostGoal",
		label = "BOOST_GOAL",
		default = false,
		ids = { "guild.action:premium_progress_bar", "guild-premium-progress-bar" },
	},
	{ key = "quests", label = "QUESTS", default = false, labels = { { english = "Quests", string = "QUESTS" } } },
	{ key = "shop", label = "SHOP", default = false, labels = { { english = "Shop", string = "COLLECTIBLES_SHOP" } } },
	{ key = "nitroButton", label = "NITRO_BUTTON", default = false, labels = { { english = "Nitro", string = "PREMIUM" } } },
	{
		key = "orbsBalance",
		label = "ORBS_BALANCE",
		default = false,
		ids = { "orbs-balance" },
		texts = { { suffix = " Orbs", string = "USER_PROFILE_ACCOUNT_POPOUT_ORBS_MENU_ITEM_LABEL", path = "^^^^" } },
	},
	{ key = "questDock", label = "QUEST_DOCK", default = false, ids = { "quest-dock", "quest_dock" } },
	{
		key = "profileTabs",
		label = "PROFILE_TABS",
		default = false,
		labels = {
			{ english = "Activity", string = "USER_PROFILE_ACTIVITY" },
			{ english = "Wishlist", string = "USER_PROFILE_WISHLIST" },
			{ english = "Board", string = "USER_PROFILE_WIDGETS" },
		},
	},
	{ key = "paymentQuests", label = "PAYMENT_QUESTS", default = false, ids = { "Quests" } },
	{ key = "paymentShop", label = "PAYMENT_SHOP", default = false, ids = { "Shop" } },
	{
		key = "paymentNitro",
		label = "PAYMENT_NITRO",
		default = false,
		ids = { "Nitro Home", "Get Nitro" },
		labels = { { english = "Get Nitro", string = "PREMIUM_SETTINGS_GET" } },
	},
	{
		key = "paymentSubscriptions",
		label = "PAYMENT_SUBSCRIPTIONS",
		default = false,
		ids = { "My Subscriptions", "Manage Subscriptions" },
	},
	{ key = "paymentBoosts", label = "PAYMENT_BOOSTS", default = false, ids = { "Server Boost" } },
	{ key = "paymentGifts", label = "PAYMENT_GIFTS", default = false, ids = { "Gift Inventory" } },
}

local DECORATIONS = {
	{ key = "avatarDecorations", label = "AVATAR_DECORATIONS", fields = { "avatar_decoration_data" } },
	{ key = "nameplates", label = "NAMEPLATES", fields = { "collectibles" }, profile_fields = {} },
	{ key = "profileEffects", label = "PROFILE_EFFECTS", fields = { "profile_effect" } },
	{ key = "profileFrames", label = "PROFILE_FRAMES", fields = {}, profile_fields = { "collectibles" } },
	{ key = "badges", label = "BADGES", fields = { "badges" } },
	{ key = "serverTags", label = "SERVER_TAGS", fields = { "primary_guild", "clan" } },
	{ key = "displayNameStyles", label = "DISPLAY_NAME_STYLES", fields = { "display_name_styles" } },
}

local buttons = astral.settings.section(t("SECTION_BUTTONS"))
for _, button in ipairs(BUTTONS) do
	buttons:switch(button.key, t(button.label), button.default, t($"{button.label}_SUBTITLE"))
end
local MAX_PLACEHOLDER_BYTES = 255
astral.settings.section(t("SECTION_COMPOSER")):text("placeholder", t("PLACEHOLDER"), "", {
	subtitle = t("PLACEHOLDER_SUBTITLE"),
	max_length = MAX_PLACEHOLDER_BYTES,
})
local decorations = astral.settings.section(t("SECTION_DECORATIONS"))
for _, decoration in ipairs(DECORATIONS) do
	decorations:switch(decoration.key, t(decoration.label), false, t($"{decoration.label}_SUBTITLE"))
end

local fn enabled(key, fallback)
	local value = astral.settings.get(key, fallback)
	if value == nil then
		return fallback
	end
	return value
end

local fn hide_when_enabled(button)
	return {
		when = { { setting = button.key, is = true, default = button.default } },
		hidden = true,
	}
end

for _, button in ipairs(BUTTONS) do
	for _position, id in ipairs(button.ids or {}) do
		astral.ui.patch({ id = id }, hide_when_enabled(button))
	end
	for _position, label in ipairs(button.labels or {}) do
		astral.ui.patch({ label = label.english, string = label.string }, hide_when_enabled(button))
	end
	for _position, text in ipairs(button.texts or {}) do
		astral.ui.patch({ text_suffix = text.suffix, string = text.string, path = text.path }, hide_when_enabled(button))
	end
	for _position, selector in ipairs(button.near or {}) do
		astral.ui.patch(selector, hide_when_enabled(button))
	end
end

astral.ui.relabel(astral.Target.ComposerPlaceholder, fn()
	local text = tostring(enabled("placeholder", "")):match("^%s*(.-)%s*$")
	return text != "" and text or nil
end)

local fn stripped_fields(for_profile)
	local fields = {}
	for _, decoration in ipairs(DECORATIONS) do
		if enabled(decoration.key, false) then
			for _position, field in ipairs(for_profile and decoration.profile_fields or decoration.fields) do
				fields[#fields + 1] = field
			end
		end
	end
	return fields
end

-- Discord saves the people it has seen and keeps what an update leaves out, so a field has to be
-- null to go away. A number JSON cannot hold is encoded as null.
local NULL = 0 / 0

local fn strip(value, fields)
	local changed = false
	for _, field in ipairs(fields) do
		if value[field] != nil then
			value[field] = NULL
			changed = true
		end
	end
	return changed
end

-- astral stops an addon whose callback runs too long, and Discord's first events can hold thousands
-- of people. This many fit with every decoration switched off.
local MAX_PEOPLE = 2500

local fn cleaner_of(fields)
	local cleaner = { changed = false }
	local left = MAX_PEOPLE

	fn cleaner.person(value)
		if type(value) == "table" and left > 0 then
			left -= 1
			cleaner.changed = strip(value, fields) or cleaner.changed
		end
	end

	fn cleaner.member(value)
		if type(value) == "table" then
			cleaner.person(value)
			cleaner.person(value.user)
		end
	end

	fn cleaner.each(list, clean)
		for _, entry in ipairs(type(list) == "table" and list or {}) do
			if left <= 0 then
				return
			end
			clean(entry)
		end
	end

	fn cleaner.recipients(channel)
		cleaner.each(type(channel) == "table" and channel.recipients, cleaner.person)
	end

	fn cleaner.members(list)
		cleaner.each(list, cleaner.member)
	end

	fn cleaner.message(value)
		if type(value) != "table" then
			return
		end
		cleaner.person(value.author)
		cleaner.member(value.member)
		cleaner.each(value.mentions, fn(mention)
			cleaner.person(mention)
			if type(mention) == "table" then
				cleaner.person(mention.member)
			end
		end)
		for _, key in ipairs({ "interaction", "interaction_metadata" }) do
			if type(value[key]) == "table" then
				cleaner.person(value[key].user)
			end
		end
		cleaner.message(value.referenced_message)
	end

	fn cleaner.row(item)
		if type(item) == "table" then
			cleaner.member(item.member)
		end
	end

	return cleaner
end

-- Discord keeps the people of these events, so a decoration left in one of them shows everywhere.
-- Only the places that hold people are visited, because the first events are large.
local EVENTS = {
	[astral.DispatchType.Ready] = fn(clean, data)
		clean.person(data.user)
		clean.each(data.users, clean.person)
		clean.each(data.merged_members, clean.members)
		clean.each(data.private_channels, clean.recipients)
	end,
	[astral.DispatchType.ReadySupplemental] = fn(clean, data)
		clean.each(data.lazy_private_channels, clean.recipients)
		clean.each(data.merged_members, clean.members)
	end,
	INITIAL_GUILD = fn(clean, data)
		clean.members(data.members)
		clean.each(data.last_messages, clean.message)
	end,
	[astral.DispatchType.GuildCreate] = fn(clean, data)
		clean.members(data.members)
	end,
	[astral.DispatchType.GuildMembersChunk] = fn(clean, data)
		clean.members(data.members)
	end,
	GUILD_MEMBER_LIST_UPDATE = fn(clean, data)
		clean.each(data.ops, fn(op)
			if type(op) == "table" then
				clean.row(op.item)
				clean.each(op.items, clean.row)
			end
		end)
	end,
	PASSIVE_UPDATE_V2 = fn(clean, data)
		clean.members(data.updated_members)
	end,
	[astral.DispatchType.ThreadListSync] = fn(clean, data)
		clean.each(data.most_recent_messages, clean.message)
	end,
	[astral.DispatchType.ThreadMembersUpdate] = fn(clean, data)
		clean.each(data.added_members, clean.row)
	end,
	[astral.DispatchType.ChannelCreate] = fn(clean, data)
		clean.recipients(data)
	end,
	[astral.DispatchType.ChannelRecipientAdd] = fn(clean, data)
		clean.person(data.user)
	end,
	[astral.DispatchType.RelationshipAdd] = fn(clean, data)
		clean.person(data.user)
	end,
	[astral.DispatchType.VoiceStateUpdate] = fn(clean, data)
		clean.member(data.member)
	end,
	[astral.DispatchType.TypingStart] = fn(clean, data)
		clean.member(data.member)
	end,
	[astral.DispatchType.MessageReactionAdd] = fn(clean, data)
		clean.member(data.member)
	end,
	[astral.DispatchType.UserUpdate] = fn(clean, data)
		clean.person(data)
	end,
	[astral.DispatchType.GuildMemberAdd] = fn(clean, data)
		clean.member(data)
	end,
	[astral.DispatchType.GuildMemberUpdate] = fn(clean, data)
		clean.member(data)
	end,
	[astral.DispatchType.MessageCreate] = fn(clean, data)
		clean.message(data)
	end,
	[astral.DispatchType.MessageUpdate] = fn(clean, data)
		clean.message(data)
	end,
}

local fn strip_event(event)
	local fields = stripped_fields(false)
	local clean_event = EVENTS[event.type]
	if #fields == 0 or not clean_event or type(event.data) != "table" then
		return nil
	end
	local clean = cleaner_of(fields)
	clean_event(clean, event.data)
	return clean.changed and event.data or nil
end

local event_types = {}
for name in pairs(EVENTS) do
	event_types[#event_types + 1] = name
end

local subscription
local fn follow_events()
	local wanted = #stripped_fields(false) > 0
	if wanted and not subscription then
		subscription = astral.events.on(astral.Event.Gateway, strip_event, event_types)
	elseif subscription and not wanted then
		astral.events.off(subscription)
		subscription = nil
	end
end

follow_events()
for _, decoration in ipairs(DECORATIONS) do
	astral.settings.on_change(decoration.key, follow_events)
end

-- The picture of a server tag sits beside its text, so this hides the tag at once, before a restart.
astral.ui.patch({ source = "https://cdn.discordapp.com/clan-badges/", path = "^" }, {
	when = { { setting = "serverTags", is = true, default = false } },
	hidden = true,
})

local fn strip_response(strip_body)
	return fn(_, response)
		if response.status != 200 then
			return nil
		end
		local body = astral.json.decode(response.body)
		return type(body) == "table" and strip_body(body) and { body = astral.json.encode(body) } or nil
	end
end

-- Searches answer with lists of messages inside a list, and pins wrap each message.
local fn clean_messages(clean, value)
	if type(value) != "table" then
		return
	end
	if value.author then
		clean.message(value)
	elseif value.message then
		clean.message(value.message)
	else
		clean.each(value.messages or value.items or value, |entry| -> clean_messages(clean, entry))
	end
end

local fn strip_messages(body)
	local clean = cleaner_of(stripped_fields(false))
	clean_messages(clean, body)
	return clean.changed
end

local MESSAGE_ROUTES = {
	"^/api/v%d+/channels/%d+/messages$",
	"^/api/v%d+/channels/%d+/messages/pins$",
	"^/api/v%d+/channels/%d+/messages/search$",
	"^/api/v%d+/guilds/%d+/messages/search$",
	"^/api/v%d+/users/@me/mentions$",
}

for _, path in ipairs(MESSAGE_ROUTES) do
	astral.net.intercept({ method = "GET", path = path, response = strip_response(strip_messages) })
end

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/users/%d+/profile$",
	response = strip_response(fn(profile)
		local clean = cleaner_of(stripped_fields(false))
		clean.person(profile.user)
		clean.member(profile.guild_member)
		clean.each(profile.mutual_friends, clean.person)
		local changed = clean.changed
		if enabled("badges", false) and profile.badges != nil then
			profile.badges = astral.json.array()
			changed = true
		end
		local profile_fields = stripped_fields(true)
		for _, part in ipairs({ "user_profile", "guild_member_profile" }) do
			if type(profile[part]) == "table" then
				changed = strip(profile[part], profile_fields) or changed
			end
		end
		return changed
	end),
})
