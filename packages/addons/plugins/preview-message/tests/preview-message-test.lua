local build, press, gateway, watch, opened, selector
local timers = {}
local stopped, toast
local folder = arg[1]:match("(.*/)") or "./"
package.path = $"{folder}?.lua;{package.path}"
local text = "hello **world** :wave: https://cdn.discordapp.com/attachments/1/2/photo.png "
	.. "https://cdn.discordapp.com/attachments/1/3/loop.gif?size=96 "
	.. "https://cdn.discordapp.com/attachments/1/4/clip.mp4?ex=1 "
	.. "https://cdn.discordapp.com/attachments/1/5/document.pdf"
local preview_text = text
astral = {
	log = fn() end,
	SheetItemType = { Text = "text", Image = "image", Video = "video", Attachment = "attachment", Message = "message" },
	SheetAlign = { Top = "top", Center = "center" },
	SheetColor = { Muted = "muted" },
	i18n = {
		t = |key| -> key,
	},
	events = {
		on = fn(_, func)
			gateway = func
		end,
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
		me = || -> nil,
		channel_guild = |channel| -> channel == "31" and "32" or nil,
		guild = fn(id)
			assert(id == "32")
			return {
				roles = {
					["33"] = { position = 3, color = 0x010203 },
					["34"] = { position = 7, colors = { primary_color = 0xDDAAFF } },
					["35"] = { position = 8, color = 0 },
				},
			}
		end,
		member = fn(guild, id)
			assert(guild == "32" and id == "1")
			return { nick = "Server name", roles = { "33", "35", "34" } }
		end,
		user = fn(id)
			return {
				id = id,
				username = "me",
				avatar_decoration_data = { asset = "frame" },
				primary_guild = { identity_enabled = true, tag = "ADA", badge = "badge", identity_guild_id = "32" },
			}
		end,
		emoji_named = fn(name, guild)
			assert(name == "wave" and guild == "32")
			return { id = "42", animated = true }
		end,
	},
	messages = {
		preview = |content| -> not stopped and content or nil,
	},
	toasts = {
		info = fn(shown)
			toast = shown
		end,
	},
	time = {
		after = fn(_, func)
			timers[#timers + 1] = func
		end,
	},
	ui = {
		composer = fn(func)
			watch = func
		end,
		refresh = fn() end,
		composer_text = || -> text,
		sheet = fn(spec)
			opened = spec
			return { close = fn() end }
		end,
		composer_button = fn(key, options, on_press)
			selector = key
			build = || -> options.visible() and { action = key, label = options.label, icon = options.icon } or nil
			press = on_press
		end,
	},
}
dofile(arg[1])

assert(selector == "preview")
local button = build()
assert(button and button.icon == "res://ic_mana_eye" and button.action == "preview")
text = "   "
assert(build() == nil)
text = preview_text
watch(text, { channel_id = "31", guild_id = "32" })
gateway({ type = astral.DispatchType.Ready, data = { user = { id = "1" } } })
press({ channel_id = "31" })
assert(opened and opened.title == "MESSAGE_PREVIEW")
local row = opened.items[1]
assert(row.type == astral.SheetItemType.Message)
assert(row.author.name == "Server name" and row.author.color == 0xDDAAFF)
assert(row.author.avatar_url == "https://cdn.discordapp.com/embed/avatars/0.png")
assert(
	row.author.decoration_url
		== "https://cdn.discordapp.com/avatar-decoration-presets/frame.png?size=96&passthrough=true"
)
assert(row.author.guild_badge_url == "https://cdn.discordapp.com/guild-tag-badges/32/badge.png?size=32")
assert(row.author.guild_tag == "ADA")
assert(row.content == text)
opened, stopped = nil, true
press({ channel_id = "31" })
assert(opened == nil and toast == "NOT_SENT")
local bold, emoji = false, false
for _, run in ipairs(row.runs or {}) do
	bold = bold or run.style == "bold"
	emoji = emoji or (run.style == "image" and run.image == "https://cdn.discordapp.com/emojis/42.gif?size=96")
end
assert(bold and emoji)
assert(
	row.attachments[1].type == astral.SheetItemType.Image
		and row.attachments[1].url == "https://cdn.discordapp.com/attachments/1/2/photo.png"
)
assert(
	row.attachments[2].type == astral.SheetItemType.Image
		and row.attachments[2].url == "https://cdn.discordapp.com/attachments/1/3/loop.gif?size=96"
)
assert(
	row.attachments[3].type == astral.SheetItemType.Video
		and row.attachments[3].url == "https://cdn.discordapp.com/attachments/1/4/clip.mp4?ex=1"
)
assert(row.attachments[4].type == astral.SheetItemType.Attachment and row.attachments[4].filename == "document.pdf")
text = "  "
opened = nil
press({})
assert(opened == nil)
print("preview-message ok")
