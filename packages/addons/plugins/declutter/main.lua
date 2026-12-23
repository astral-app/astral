local t = astral.i18n.t
require("lib.server-themes")

local BUTTONS = {
	{ key = "gift", label = "GIFT", default = true, ids = { "composer.gift" } },
	{ key = "voiceMessage", label = "VOICE_MESSAGE", default = false, ids = { "Record Voice Message" } },
	{ key = "voiceCall", label = "VOICE_CALL", default = false, ids = { "dm.call", "dm-call-button" } },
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
end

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

local fn strip_user(user, fields)
	if type(user) != "table" then
		return false
	end
	local changed = false
	for _, field in ipairs(fields) do
		if user[field] != nil then
			user[field] = nil
			changed = true
		end
	end
	return changed
end

local fn strip_message(message, fields)
	if type(message) != "table" then
		return false
	end
	local changed = strip_user(message.author, fields)
	if type(message.member) == "table" then
		changed = strip_user(message.member, fields) or changed
		changed = strip_user(message.member.user, fields) or changed
	end
	for _, mention in ipairs(message.mentions or {}) do
		changed = strip_user(mention, fields) or changed
	end
	changed = strip_message(message.referenced_message, fields) or changed
	return changed
end

astral.events.on(astral.Event.Gateway, fn(event)
	local fields = stripped_fields(false)
	if #fields == 0 then
		return nil
	end
	return strip_message(event.data, fields) and event.data or nil
end, { astral.DispatchType.MessageCreate, astral.DispatchType.MessageUpdate })

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/channels/%d+/messages$",
	response = fn(_, response)
		local fields = stripped_fields(false)
		if #fields == 0 or response.status != 200 then
			return nil
		end
		local messages = astral.json.decode(response.body)
		if type(messages) != "table" then
			return nil
		end
		local changed = false
		for _position, message in ipairs(messages) do
			changed = strip_message(message, fields) or changed
		end
		return changed and { body = astral.json.encode(messages) } or nil
	end,
})

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/users/%d+/profile$",
	response = fn(_, response)
		local fields = stripped_fields(false)
		local profile_fields = stripped_fields(true)
		if (#fields == 0 and #profile_fields == 0) or response.status != 200 then
			return nil
		end
		local profile = astral.json.decode(response.body)
		if type(profile) != "table" then
			return nil
		end
		local changed = strip_user(profile.user, fields)
		changed = strip_user(profile.user_profile, profile_fields) or changed
		changed = strip_user(profile.guild_member, fields) or changed
		changed = strip_user(profile.guild_member_profile, profile_fields) or changed
		return changed and { body = astral.json.encode(profile) } or nil
	end,
})
