local t = astral.i18n.t

local USE_EXTERNAL_EMOJIS = 1 << 18
local USE_EXTERNAL_STICKERS = 1 << 37
local PREMIUM_ATTEMPTS = 12
local PREMIUM_RETRY_MS = 5000
local PERMISSION_TTL_MS = 10000
local GUILD_NAMES_TTL_MS = 30000

local settings = astral.settings.section(t("EMOJIS"))
settings:switch("emojis", t("EMOJIS"), true, t("EMOJIS_SUBTITLE"))
settings:switch("stickers", t("STICKERS"), true, t("STICKERS_SUBTITLE"))

local CACHE_LIMIT = 512

local fn memo()
	local entries, count = {}, 0
	return {
		get = fn(_, key)
			return entries[key]
		end,
		set = fn(_, key, value)
			if entries[key] == nil then
				if count >= CACHE_LIMIT then
					entries, count = {}, 0
				end
				count += 1
			end
			entries[key] = value
		end,
	}
end

local items = memo()
local channel_guilds = memo()
local external_uses = memo()
local guild_names = nil
local guild_names_at = 0

local fn guild_of(channel_id)
	if not channel_id then
		return nil
	end
	local cached = channel_guilds:get(channel_id)
	if cached != nil then
		return cached or nil
	end
	local guild = astral.discord.channel_guild(channel_id)
	channel_guilds:set(channel_id, guild or false)
	return guild
end

local fn fetch(kind, id)
	local item
	if kind == "emojis" then
		item = astral.discord.emoji(id)
	else
		item = astral.discord.sticker(id)
	end
	if not item or not item.guild_id then
		return nil
	end
	return { guild = item.guild_id, animated = item.animated, available = item.available != false }
end

local fn lookup(kind, id)
	local key = kind .. ":" .. tostring(id)
	local cached = items:get(key)
	if cached != nil then
		return cached or nil
	end
	local item = fetch(kind, id)
	items:set(key, item or false)
	return item
end

local premium

local fn load_premium(attempt)
	astral.discord.request({ path = "/users/@me" }, fn(response)
		local ok, user = pcall(astral.json.decode, response and response.ok and response.body or "")
		if ok and type(user) == "table" then
			premium = (math.tointeger(user.premium_type) or 0) > 0
			astral.ui.refresh()
		elseif attempt < PREMIUM_ATTEMPTS then
			astral.time.after(PREMIUM_RETRY_MS, fn()
				load_premium(attempt + 1)
			end)
		end
	end)
end

local fn has_nitro()
	return premium == true
end

local fn may_use_external(guild, channel_id, permission)
	local key = tostring(channel_id) .. ":" .. tostring(permission)
	local now = astral.time.now_ms()
	local cached = external_uses:get(key)
	if cached and now - cached.at < PERMISSION_TTL_MS then
		return cached.allowed
	end
	local me = astral.discord.me()
	local permissions = me and astral.discord.permissions(guild, me, channel_id)
	local allowed = not permissions or (permissions & permission) != 0
	external_uses:set(key, { allowed = allowed, at = now })
	return allowed
end

local fn usable(item, kind, channel_id, permission)
	if not item.available then
		return false
	end
	local guild = guild_of(channel_id)
	if item.guild == guild then
		return kind != "emojis" or not item.animated or has_nitro()
	end
	if not has_nitro() then
		return false
	end
	return not guild or may_use_external(guild, channel_id, permission)
end

local fn external_blocked(channel_id, permission)
	if not has_nitro() then
		return true
	end
	local guild = guild_of(channel_id)
	return guild != nil and not may_use_external(guild, channel_id, permission)
end

local fn hide_unless(kind, setting, permission)
	return fn(node)
		if not astral.settings.values[setting] or premium == nil then
			return nil
		end
		local item = lookup(kind, node.key)
		if item and usable(item, kind, node.channel_id, permission) then
			return nil
		end
		if not item and not external_blocked(node.channel_id, permission) then
			return nil
		end
		return { hidden = true }
	end
end

local fn servers_named(text)
	local now = astral.time.now_ms()
	if not guild_names or now - guild_names_at >= GUILD_NAMES_TTL_MS then
		guild_names = {}
		guild_names_at = now
		for _, guild in ipairs(astral.discord.guilds()) do
			local name = guild.name:lower()
			guild_names[name] = guild_names[name] or {}
			table.insert(guild_names[name], guild.id)
		end
	end
	return guild_names[text:lower()] or {}
end

local fn hide_unusable_header(node)
	local values = astral.settings.values
	if not values.emojis or not values.stickers or premium == nil or (node.text ?? "") == "" then
		return nil
	end
	local current = guild_of(node.channel_id)
	local servers = servers_named(node.text)
	if #servers == 0 then
		return nil
	end
	for _, guild in ipairs(servers) do
		if guild == current or not external_blocked(node.channel_id, USE_EXTERNAL_EMOJIS) then
			return nil
		end
	end
	return { hidden = true }
end

astral.ui.patch({ within = "xp.grid", text_suffix = "" }, hide_unusable_header)
astral.ui.patch({ id = "expression.emoji:custom:" }, hide_unless("emojis", "emojis", USE_EXTERNAL_EMOJIS))
astral.ui.patch({ id = "expression.sticker:" }, hide_unless("stickers", "stickers", USE_EXTERNAL_STICKERS))

for _, key in ipairs({ "emojis", "stickers" }) do
	astral.settings.on_change(key, fn()
		astral.ui.refresh()
	end)
end

load_premium(1)
