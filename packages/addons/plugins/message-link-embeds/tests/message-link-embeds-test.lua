local build, press, opened
local scheduled, redraws = {}, {}
local messages = {
	["10"] = { content = "look https://discord.com/channels/1/2/3 and https://discord.com/channels/@me/4/5" },
}
local requests = {}
local IMAGE_EMBED = "image"
local raw = {
	["3"] = {
		id = "3",
		content = "linked text <:wave:42> <@77>",
		author = {
			id = "77",
			global_name = "Ada",
			avatar = "abc",
			primary_guild = { identity_enabled = true, tag = "ADA", badge = "b1", identity_guild_id = "1" },
		},
		attachments = {
			{ content_type = "image/png", url = "https://cdn.discordapp.com/a.png", width = 480, height = 240 },
			{ content_type = "video/mp4", url = "https://cdn.discordapp.com/v.mp4", width = 1280, height = 720 },
			{ content_type = "application/zip", url = "https://cdn.discordapp.com/f.zip", filename = "f.zip" },
		},
		embeds = {
			{ type = "gifv", video = { proxy_url = "https://media.discordapp.net/g.mp4", width = 200, height = 200 } },
			{
				type = IMAGE_EMBED,
				thumbnail = { proxy_url = "https://media.discordapp.net/i.png", width = 100, height = 50 },
			},
		},
	},
}
local now = 2 * 86400000
local gateway, gateway_types, ahead
astral = {
	cache = {
		lru = fn()
			local entries = {}
			return {
				get = |_, key| -> entries[key],
				has = |_, key| -> entries[key] != nil,
				set = fn(_, key, value)
					entries[key] = value
				end,
				delete = fn(_, key)
					entries[key] = nil
				end,
			}
		end,
	},
	log = fn() end,
	i18n = {
		t = |key, args| -> args and args.time and $"{key}:{args.time}" or key,
	},
	time = {
		iso = fn(milliseconds, options)
			local day = 25 + (milliseconds or 0) // 86400000
			return options?.local_time and $"2026-11-{day} 16:32" or $"2026-11-{day} 15:32 UTC"
		end,
		now_ms = || -> now,
		after = fn(_, func)
			scheduled[#scheduled + 1] = func
		end,
	},
	snowflake = {
		timestamp = || -> 0,
	},
	discord = {
		image_url = fn(kind, target)
			if kind == "sticker" then
				return $"https://cdn.discordapp.com/stickers/{target.id}.json"
			elseif kind == "decoration" then
				return $"https://cdn.discordapp.com/avatar-decoration-presets/{target.asset}.png?size=96&passthrough=true"
			end
			return $"https://cdn.discordapp.com/guild-tag-badges/{target.identity_guild_id}/{target.badge}.png?size=32"
		end,
		avatar_url = fn(user, options)
			local cdn, format = "https://cdn.discordapp.com", options.format or "webp"
			local member = options.guild and astral.discord.member(options.guild, user.id)
			if member?.avatar then
				return $"{cdn}/guilds/{options.guild}/users/{user.id}/avatars/{member.avatar}.{format}?size={options.size}"
			end
			if user.avatar then
				return $"{cdn}/avatars/{user.id}/{user.avatar}.{format}?size={options.size}"
			end
			return $"{cdn}/embed/avatars/{((math.tointeger(tonumber(user.id)) or 0) >> 22) % 6}.png"
		end,
		guild = fn(id)
			return id == "1"
					and {
						id = "1",
						roles = {
							["5"] = { colors = { primary_color = 0x00FF00 }, position = 2 },
							["6"] = { colors = { primary_color = 0xFF0000 }, position = 1 },
						},
					}
				or nil
		end,
		member = |guild, user| -> guild == "1" and user == "77" and { roles = { "6", "5" } } or nil,
		user = |id| -> id == "77" and { global_name = "Ada" } or nil,
		message = |_, id| -> messages[id],
		raw_message = |_, id| -> raw[id],
		fetch = fn(_, target)
			local record = raw[target.message_id]
			if record == nil then
				requests[#requests + 1] = target
			end
			return record
		end,
	},
	json = {
		decode = fn(text)
			return text == "fetched"
					and { { id = "5", content = "fetched text", author = { id = "8", username = "bo" } } }
				or nil
		end,
	},
	events = {
		on = fn(event, func, types)
			if event == "messages.ahead" then
				ahead = func
				return
			end
			gateway, gateway_types = func, types
		end,
	},
	Event = { Gateway = "gateway", MessagesAhead = "messages.ahead" },
	ui = {
		screen = || -> nil,
		text_width = || -> nil,
		insert = fn(_, func, on_press)
			build, press = func, on_press
		end,
		open_channel = fn(channel, message)
			opened = $"{channel}/{message}"
		end,
		refresh = fn(target)
			redraws[#redraws + 1] = target?.message or "everything"
		end,
	},
}
dofile(arg[1])
local cards = build({ message_id = "10", channel_id = "9" })
assert(#cards == 1 and cards[1].action == "2:3")
local avatar, column = cards[1].children[1], cards[1].children[2]
assert(avatar.icon == "https://cdn.discordapp.com/avatars/77/abc.png?size=80" and avatar.radius == 20)
local header = column.children[1].children
assert(header[1].text == "Ada" and header[1].color == 0xFF00FF00)
assert(header[2].children[2].text == "ADA")
assert(header[2].children[1].icon == "https://cdn.discordapp.com/guild-tag-badges/1/b1.png?size=32")
assert(header[3].text == "2026-11-25 16:32")
now = 86400000 + 5
assert(build({ message_id = "10", channel_id = "9" })[1].children[2].children[1].children[3].text == "YESTERDAY_AT:16:32")
now = 5
assert(build({ message_id = "10", channel_id = "9" })[1].children[2].children[1].children[3].text == "TODAY_AT:16:32")
now = 2 * 86400000

assert(gateway_types[1] == astral.DispatchType.MessageCreate and gateway_types[2] == astral.DispatchType.MessageUpdate)
assert(build({ message_id = "30", channel_id = "9" }) == nil)
local redrawn_before = #redraws
assert(gateway({ data = { id = "30", content = "new https://discord.com/channels/1/2/3" } }) == nil)
assert(#redraws == redrawn_before + 1 and redraws[#redraws] == "30")
gateway({ data = { id = "30", content = "new https://discord.com/channels/1/2/3" } })
assert(#redraws == redrawn_before + 1, "the same text redraws nothing")
assert(#build({ message_id = "30", channel_id = "9" }) == 1)
gateway({ data = { id = "31", content = "no links here" } })
assert(#redraws == redrawn_before + 1)
assert(column.children[2].text == "linked text <:wave:42> @Ada")
assert(cards[1].align == astral.Align.Start)
local image = column.children[3]
assert(image.type == astral.InsertNodeType.Image and image.width == 240 and image.height == 120 and image.animated)
astral.ui.screen = || -> { width = 402 }
local narrow = build({ message_id = "10", channel_id = "9" })[1].children[2].children[3]
assert(narrow.width == 212 and narrow.height == 106)
astral.ui.screen = || -> { width = 300 }
local squeezed = build({ message_id = "10", channel_id = "9" })[1].children[2].children[1].children
assert(#squeezed == 2 and squeezed[2].text == "2026-11-25 16:32")
astral.ui.screen = || -> nil
local video = column.children[4]
assert(video.type == astral.InsertNodeType.Player and video.muted and video.width == 240 and video.height == 135)
assert(column.children[5].children[1].text == "f.zip")
assert(column.children[6].uri == "https://media.discordapp.net/g.mp4" and #column.children == 6)
raw["3"].attachments = {}
raw["3"].sticker_items = { { id = "749054660769218631", format_type = 3 }, { id = "12", format_type = 1 } }
local embeds_only = build({ message_id = "10", channel_id = "9" })[1].children[2].children
assert(embeds_only[3].uri == "https://cdn.discordapp.com/stickers/749054660769218631.json")
assert(embeds_only[4].icon == "https://media.discordapp.net/stickers/12.png?size=160" and embeds_only[4].animated)
assert(embeds_only[6].icon == "https://media.discordapp.net/i.png" and embeds_only[6].width == 100)
assert(#requests > 0 and requests[1].channel_id == "4" and requests[1].message_id == "5")
raw["5"] = false
assert(#build({ message_id = "10", channel_id = "9" }) == 1)
raw["5"] = { id = "5", content = "fetched text", author = { id = "8", username = "bo" } }
local both = build({ message_id = "10", channel_id = "9" })
assert(#both == 2 and both[2].children[2].children[2].text == "fetched text")
press({}, cards[1].action)
assert(opened == "2/3")
assert(build({ message_id = "99", channel_id = "9" }) == nil)
assert(#scheduled == 1)
table.remove(scheduled, 1)()
redraws = {}
for _ = 1, 6 do
	for index = 1, 100 do
		assert(build({ message_id = $"missing-{index}", channel_id = "9" }) == nil)
	end
	assert(#scheduled == 1)
	table.remove(scheduled, 1)()
end
assert(#scheduled == 0 and #redraws == 600)
for _, target in ipairs(redraws) do
	assert(target != "everything")
end
local before = #requests
ahead({ channel_id = "9", older = true, messages = {
	{ id = "20", content = "see https://discord.com/channels/1/7/8" },
	{ id = "21", content = "plain" },
} })
assert(#requests == before + 1 and requests[#requests].channel_id == "7" and requests[#requests].message_id == "8")
raw["8"] = false
ahead({ channel_id = "9", older = true, messages = { { id = "20", content = "https://discord.com/channels/1/7/8" } } })
assert(#requests == before + 1)
print("message-link-embeds ok")
