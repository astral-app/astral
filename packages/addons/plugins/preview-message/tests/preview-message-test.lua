local build, press, gateway, watch, opened, selector
local timers = {}
local folder = arg[1]:match("(.*/)") or "./"
package.path = folder .. "?.lua;" .. package.path
local text = "hello **world** :wave: https://cdn.discordapp.com/files/photo.png "
	.. "https://cdn.discordapp.com/files/loop.gif https://cdn.discordapp.com/files/clip.mp4"
local preview_text = text
astral = {
	log = function() end,
	SheetItemType = { Text = "text", Image = "image", Video = "video", Column = "column", Row = "row" },
	SheetAlign = { Top = "top", Center = "center" },
	SheetColor = { Muted = "muted" },
	i18n = {
		t = function(key)
			return key
		end,
	},
	events = {
		on = function(_, fn)
			gateway = fn
		end,
	},
	discord = {
		me = function()
			return nil
		end,
		channel_guild = function(channel)
			return channel == "31" and "32" or nil
		end,
		guild = function(id)
			assert(id == "32")
			return {
				roles = {
					["33"] = { position = 3, color = 0x010203 },
					["34"] = { position = 7, colors = { primary_color = 0xDDAAFF } },
					["35"] = { position = 8, color = 0 },
				},
			}
		end,
		member = function(guild, id)
			assert(guild == "32" and id == "1")
			return { nick = "Server name", roles = { "33", "35", "34" } }
		end,
		user = function(id)
			return {
				id = id,
				username = "me",
				avatar_decoration_data = { asset = "frame" },
				primary_guild = { identity_enabled = true, tag = "ADA", badge = "badge", identity_guild_id = "32" },
			}
		end,
		emoji_named = function(name, guild)
			assert(name == "wave" and guild == "32")
			return { id = "42", animated = true }
		end,
	},
	time = {
		after = function(_, fn)
			timers[#timers + 1] = fn
		end,
	},
	ui = {
		composer = function(fn)
			watch = fn
		end,
		refresh = function() end,
		composer_text = function()
			return text
		end,
		sheet = function(spec)
			opened = spec
			return { close = function() end }
		end,
		insert = function(target, fn, on_press)
			selector, build, press = target, fn, on_press
		end,
	},
}
dofile(arg[1])

assert(selector.id == "composer.expressions" and selector.path == "^")
local button = build()
assert(button and button.width == 32 and button.action == "preview")
text = "   "
assert(build() == nil)
text = preview_text
watch(text, { channel_id = "31", guild_id = "32" })
gateway({ type = "READY", data = { user = { id = "1" } } })
press({ channel_id = "31" })
assert(opened and opened.title == "MESSAGE_PREVIEW")
local row = opened.items[1]
assert(
	row.items[1].round
		and row.items[1].decoration_url
			== "https://cdn.discordapp.com/avatar-decoration-presets/frame.png?size=96&passthrough=true"
)
local body = row.items[2]
local author = body.items[1]
assert(author.type == astral.SheetItemType.Row and author.align == astral.SheetAlign.Center)
assert(author.items[1].text == "Server name" and author.items[1].color == 0xDDAAFF)
assert(author.items[2].url == "https://cdn.discordapp.com/guild-tag-badges/32/badge.png?size=32")
assert(author.items[3].text == "ADA")
local content = body.items[2]
assert(content.text == text)
local bold, emoji = false, false
for _, run in ipairs(content.runs or {}) do
	bold = bold or run.style == "bold"
	emoji = emoji or (run.style == "image" and run.image == "https://cdn.discordapp.com/emojis/42.gif?size=96")
end
assert(bold and emoji)
assert(
	body.items[3].type == astral.SheetItemType.Image
		and body.items[3].url == "https://cdn.discordapp.com/files/photo.png"
)
assert(
	body.items[4].type == astral.SheetItemType.Image
		and body.items[4].url == "https://cdn.discordapp.com/files/loop.gif"
)
assert(
	body.items[5].type == astral.SheetItemType.Video
		and body.items[5].url == "https://cdn.discordapp.com/files/clip.mp4"
)
text = "  "
opened = nil
press({})
assert(opened == nil)
print("preview-message ok")
