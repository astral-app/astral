local links = require("lib.links")
local themes = require("lib.themes")

local EMBED_LINKS = 1 << 14
local USE_EXTERNAL_EMOJIS = 1 << 18
local NITRO = 2
local MARK = "astral_fake_nitro"
local SIGN_IN_CHECK_MS = 5000
local ALL_PERKS = 0xFFFFFFFF
local OFF = "off"
local PREVIEW_EMOJI = "https://cdn.discordapp.com/emojis/926602689213767680.webp"
local EMOJI_SIZES = {
	{ "TINY", 16 },
	{ "SMALL", 32 },
	{ "MEDIUM", 48 },
	{ "LARGE", 64 },
	{ "HUGE", 96 },
	{ "JUMBO", 128 },
}
local STICKER_SIZES = { 32, 64, 128, 160, 256, 512 }
local REMEMBERED = 2000

local t = astral.i18n.t
local values = astral.settings.values

local fn choices(sizes, describe)
	local options = {}
	for index, size in ipairs(sizes) do
		options[index] = describe(size)
	end
	return options
end

local emoji_section = astral.settings.section(t("EMOJIS"))
emoji_section:choice(
	"emojiSize",
	t("EMOJI_SIZE"),
	choices(
		EMOJI_SIZES,
			|size| -> astral.settings.option(tostring(size[2]), t(size[1]), tostring(size[2]))
	),
	"48"
)
emoji_section:button("preview", t("PREVIEW"), fn()
	astral.ui.sheet({
		title = t("PREVIEW"),
		compact = true,
		items = {
			{
				type = astral.SheetItemType.Image,
				url = $"{PREVIEW_EMOJI}?size={values.emojiSize}",
				width = tonumber(values.emojiSize),
				height = tonumber(values.emojiSize),
			},
		},
	}, fn() end)
end)
emoji_section:switch("hyperLink", t("HYPERLINK_EMOJIS"), true)
emoji_section:switch("transformEmoji", t("SHOW_EMOJIS"), true, t("SHOW_EMOJIS_SUBTITLE"))

local sticker_section = astral.settings.section(t("STICKERS"))
sticker_section:switch("stickerHyperLink", t("HYPERLINK_STICKERS"), true)
sticker_section:choice(
	"stickerSize",
	t("STICKER_SIZE"),
	choices(STICKER_SIZES, |size| -> astral.settings.option(tostring(size), $"{size} px")),
	"160"
)
sticker_section:switch("transformSticker", t("SHOW_STICKERS"), true, t("SHOW_STICKERS_SUBTITLE"))

astral.settings.section(t("EMBED_LINKS")):switch(
	"askBeforeUnembeddedLinks",
	t("ASK_FIRST"),
	true,
	t("ASK_FIRST_SUBTITLE")
)

local theme_options = { astral.settings.option(OFF, t("THEME_OFF")) }
for _, preset in ipairs(themes.presets) do
	theme_options[#theme_options + 1] = astral.settings.option(tostring(preset.id), preset.name)
end
local nitro_section = astral.settings.section(t("NITRO"))
nitro_section:switch("unlock", t("UNLOCK"), true, t("UNLOCK_SUBTITLE"))
nitro_section:choice("theme", t("THEME"), theme_options, OFF, t("THEME_SUBTITLE"))

local fn parsed(text)
	local ok, body = pcall(astral.json.decode, text or "")
	return ok and type(body) == "table" and body or nil
end

local fn decoded(response)
	return response?.ok and parsed(response.body) or nil
end

local account, real_premium
local settings_seen = false

local fn has_nitro()
	return (real_premium or 0) > 0
end

local fn remember_premium(user)
	real_premium = math.tointeger(tonumber(user.premium_type)) or 0
	account = {}
	for key, value in user do
		account[key] = value
	end
end

local fn give_perks(user, premium)
	user.premium_type = premium
	user.premium = premium > 0
	user.perks = {
		active_perks_bitmask = premium > 0 and { ALL_PERKS, ALL_PERKS } or astral.json.array(),
		config_by_perk = {},
	}
end

local fn show_account(user, premium)
	local shown = { [MARK] = true }
	for key, value in user do
		shown[key] = value
	end
	give_perks(shown, premium)
	astral.gateway.dispatch(astral.DispatchType.UserUpdate, shown)
end

local fn update_account()
	if account and not has_nitro() then
		show_account(account, values.unlock and NITRO or real_premium)
	end
end

local fn share_settings()
	if values.theme == OFF or settings_seen or not astral.discord.me() then
		return
	end
	astral.discord.request({ path = themes.settings_path }, fn(response)
		local proto = decoded(response)?.settings
		if type(proto) == "string" and not settings_seen then
			settings_seen = astral.gateway.dispatch(astral.DispatchType.UserSettingsProtoUpdate, {
				partial = false,
				settings = { type = themes.PREFERENCES, proto = proto },
			})
		end
	end)
end

local fn load_account()
	if account then
		return
	end
	if not astral.discord.me() then
		astral.time.after(SIGN_IN_CHECK_MS, load_account)
		return
	end
	astral.discord.request({ path = "/users/@me" }, fn(response)
		local user = decoded(response)
		if user and user.id == astral.discord.me() then
			remember_premium(user)
			update_account()
			share_settings()
		end
	end)
end

astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == astral.DispatchType.Resumed then
		astral.time.after(0, fn()
			if account then
				update_account()
			else
				load_account()
			end
			share_settings()
		end)
		return nil
	end
	local ready = event.type == astral.DispatchType.Ready
	settings_seen = settings_seen or (ready and event.data.user_settings_proto != nil)
	local user = ready and event.data.user or event.data
	if type(user) != "table" then
		return nil
	end
	if user[MARK] then
		user[MARK] = nil
		return event.data
	end
	if not ready and user.id != astral.discord.me() then
		return nil
	end
	if user.premium_type != nil or ready then
		remember_premium(user)
	end
	if has_nitro() or not values.unlock then
		return nil
	end
	give_perks(user, NITRO)
	return event.data
end, {
	astral.DispatchType.Ready,
	astral.DispatchType.Resumed,
	astral.DispatchType.UserUpdate,
})

local fn preset_of(theme)
	return theme != OFF and themes.find(math.tointeger(tonumber(theme))) or nil
end

local fn apply_theme()
	local preset = preset_of(values.theme)
	if preset then
		astral.discord.override_setting(
			themes.base_path,
			preset.light and themes.LIGHT or themes.DARK
		)
		astral.discord.override_setting(themes.preset_path, preset.id)
		share_settings()
	else
		astral.discord.clear_setting(themes.preset_path)
		astral.discord.clear_setting(themes.base_path)
	end
end

local kept_here = {}

astral.net.intercept({
	method = "PATCH",
	path = themes.route,
	request = fn(request)
		if has_nitro() or not values.unlock then
			return nil
		end
		local body = parsed(request.body)
		local settings = body
			and type(body.settings) == "string"
			and astral.base64.decode(body.settings)
		local picked = settings and themes.picked(settings)
		if not picked then
			return nil
		end
		local theme = themes.find(picked) and tostring(picked) or OFF
		if theme == OFF then
			astral.settings.set("theme", OFF)
			return nil
		end
		kept_here[request.id] = theme
		local other_change = theme == values.theme
		body.settings = other_change
				and astral.base64.encode(themes.without_preset(settings))
			or ""
		return { body = astral.json.encode(body) }
	end,
	-- Discord shows the settings its server answers with, which know nothing of the theme kept here.
	response = fn(request, response)
		local theme = kept_here[request.id]
		kept_here[request.id] = nil
		if theme then
			astral.time.after(0, fn()
				astral.settings.set("theme", theme)
				apply_theme()
			end)
		end
		local preset = preset_of(theme or values.theme)
		local body = preset and parsed(response.body)
		local settings = body
			and type(body.settings) == "string"
			and astral.base64.decode(body.settings)
		if not settings then
			return nil
		end
		body.settings = astral.base64.encode(themes.shown_over(settings, preset))
		return { body = astral.json.encode(body) }
	end,
})

local stickers = astral.cache.lru(REMEMBERED)
local fake_emojis = astral.cache.lru(REMEMBERED)
local fake_stickers = astral.cache.lru(REMEMBERED)

local fn learn_stickers(ids, done)
	local left = 1
	local fn finished()
		left -= 1
		if left == 0 then
			done()
		end
	end
	for _, id in ipairs(ids) do
		if stickers:get(id) == nil then
			left += 1
			astral.discord.request({ path = $"/stickers/{id}" }, fn(response)
				local sticker = decoded(response)
				if sticker then
					stickers:set(id, sticker)
				end
				finished()
			end)
		end
	end
	finished()
end

local fn allowed(channel, guild, permission)
	local me = astral.discord.me()
	local granted = me and astral.discord.permissions(guild, me, channel)
	return granted == nil or granted & permission != 0
end

local fn emoji_usable(channel, guild)
	return fn(id)
		local emoji = astral.discord.emoji(id)
		if not emoji?.guild_id or emoji.available == false then
			return false
		end
		if has_nitro() then
			return emoji.guild_id == guild
				or guild == nil
				or allowed(channel, guild, USE_EXTERNAL_EMOJIS)
		end
		return emoji.guild_id == guild and not emoji.animated
	end
end

local fn restore(context, text)
	if context.operation != "create"
		or text == ""
		or astral.ui.composer_channel() != context.channel_id
	then
		return
	end
	if (astral.ui.composer_text() ?? "") == "" then
		astral.ui.insert_text(text)
	end
end

local prompts, prompting = {}, false

local fn next_prompt()
	local prompt = not prompting and table.remove(prompts, 1)
	if not prompt then
		return
	end
	prompting = true
	astral.ui.confirm({
		title = t("WONT_EMBED"),
		message = t("WONT_EMBED_MESSAGE"),
		confirm = t("SEND_ANYWAY"),
		cancel = t("CANCEL"),
		destructive = true,
	}, fn(accepted)
		prompting = false
		prompt(accepted)
		next_prompt()
	end)
end

local fn ask(answered)
	prompts[#prompts + 1] = answered
	next_prompt()
end

local fn convert_stickers(message, guild)
	local picked = {}
	for index, id in ipairs(message.sticker_ids) do
		picked[index] = { id = id, sticker = stickers:get(id) }
	end
	local plan = links.plan_stickers(picked, {
		guild = guild,
		size = values.stickerSize,
		hyperlink = values.stickerHyperLink,
	})
	if plan.kind == "links" then
		local text = message.content ?? ""
		message.content = text:match("%S") and $"{text} {plan.content}" or plan.content
		message.sticker_ids = nil
	end
	return plan.kind
end

local fn convert_emojis(message, channel, guild)
	if type(message.content) != "string" then
		return false
	end
	local content, converted = links.replace_emojis(message.content, {
		size = values.emojiSize,
		hyperlink = values.hyperLink,
		usable = emoji_usable(channel, guild),
	})
	message.content = content
	return #converted > 0
end

local fn sends_stickers(message)
	return not has_nitro() and type(message.sticker_ids) == "table" and #message.sticker_ids > 0
end

local fn convert(message, context)
	local guild = astral.discord.channel_guild(context.channel_id)
	local text = message.content ?? ""
	local changed = convert_emojis(message, context.channel_id, guild)
	if sends_stickers(message) then
		local kind = convert_stickers(message, guild)
		if kind == "unsupported" then
			astral.ui.alert(t("UNSUPPORTED"), t("UNSUPPORTED_MESSAGE"))
			restore(context, text)
			return false
		end
		changed = changed or kind == "links"
	end
	if not changed then
		return nil
	end
	if context.preview
		or not values.askBeforeUnembeddedLinks
		or not guild
		or allowed(context.channel_id, guild, EMBED_LINKS)
	then
		return message
	end
	ask(fn(accepted)
		if accepted then
			context:release(message)
		else
			context:cancel()
			restore(context, text)
		end
	end)
	return astral.net.HOLD
end

local fn unknown_stickers(message)
	if sends_stickers(message) then
		for _, id in ipairs(message.sticker_ids) do
			if stickers:get(id) == nil then
				return true
			end
		end
	end
	return false
end

astral.messages.hook({
	send = fn(message, context)
		if context.preview or not unknown_stickers(message) then
			return convert(message, context)
		end
		learn_stickers(message.sticker_ids, fn()
			local result = convert(message, context)
			if result == false then
				context:cancel()
			elseif result != astral.net.HOLD then
				context:release(result)
			end
		end)
		return astral.net.HOLD
	end,
})

local fn show(message)
	return links.show(message, {
		emojis = values.transformEmoji,
		stickers = values.transformSticker,
		emoji = astral.discord.emoji,
		sticker = |id| -> stickers:get(id) ?? astral.discord.sticker(id),
		on_emoji = fn(id)
			fake_emojis:set(id, true)
		end,
		on_sticker = fn(id)
			fake_stickers:set(id, true)
		end,
	})
end

local layer = astral.messages.layer(fn(message)
	local changed = show(message)
	local forwarded = message.message_snapshots?[1]?.message
	if type(forwarded) == "table" then
		changed = show(forwarded) or changed
	end
	if type(message.referenced_message) == "table" then
		changed = show(message.referenced_message) or changed
	end
	return changed and message or nil
end)

local fn note(text)
	return {
		type = astral.InsertNodeType.Text,
		text = text,
		size = 14,
		weight = 500,
		muted = true,
		fill = true,
		margin = { 0, 0, 0, 12 },
		position = astral.InsertPosition.Start,
	}
end

local fn note_popup(popup)
	local shown, noted_at
	astral.ui.insert(popup.picture, fn(node)
		local id = node.key:match("^(%d+)%.")
		if id and node.key:find(popup.size, 1, true) then
			shown, noted_at = id, nil
		end
		return nil
	end)
	for _, button in ipairs(popup.buttons) do
		astral.ui.insert($"{button}^", fn()
			if not shown or not popup.fakes:get(shown) or (noted_at ?? button) != button then
				return nil
			end
			noted_at = button
			return note(t(popup.text))
		end)
	end
end

note_popup({
	picture = "image:https://cdn.discordapp.com/emojis/",
	size = "size=160",
	buttons = { "emoji-favorite", "emoji-join" },
	fakes = fake_emojis,
	text = "FAKE_EMOJI",
})
note_popup({
	picture = "image:https://media.discordapp.net/stickers/",
	size = "size=320",
	buttons = { "sticker-view-more", "sticker-favorite", "sticker-join" },
	fakes = fake_stickers,
	text = "FAKE_STICKER",
})

astral.settings.on_change("theme", apply_theme)
astral.settings.on_change("unlock", update_account)
for _, key in ipairs({ "transformEmoji", "transformSticker" }) do
	astral.settings.on_change(key, || -> layer:redraw())
end

apply_theme()
load_account()

fn astral.on_stop()
	if account and not has_nitro() then
		show_account(account, real_premium)
	end
end
