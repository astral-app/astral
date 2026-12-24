local rewrites = {}
local values = {}
local changes = {}
local overrides = {}
local refreshed = 0
local taps = {}
local fn key(path)
	return table.concat(path, ".")
end
astral = {
	log = fn() end,
	events = {
		tap = fn(name, func)
			taps[name] = func
		end,
	},
	i18n = {
		t = |text| -> text,
	},
	settings = {
		values = values,
		switch = fn(name, _, default)
			values[name] = default
		end,
		on_change = fn(name, func)
			changes[name] = func
		end,
	},
	ui = {
		image_rewrite = fn(prefix, func)
			rewrites[prefix] = func
		end,
		refresh = fn()
			refreshed += 1
		end,
	},
	discord = {
		override_setting = fn(path, value)
			overrides[key(path)] = value
		end,
		clear_setting = fn(path)
			overrides[key(path)] = nil
		end,
		guild = |id| -> id == "9" and { id = id } or nil,
		emoji = fn(id)
			if id == "5" then
				return { id = id, name = "wave", animated = true }
			end
			if id == "6" then
				return { id = id, name = "github", animated = false }
			end
			return nil
		end,
	},
}
dofile(arg[1])
local cdn = rewrites["https://cdn.discordapp.com/"]
local media = rewrites["https://media.discordapp.net/"]
local avatars = cdn
assert(
	avatars("https://cdn.discordapp.com/avatars/1/a_abc123.webp?size=44")
		== "https://cdn.discordapp.com/avatars/1/a_abc123.webp?size=44&animated=true"
)
assert(avatars("https://cdn.discordapp.com/avatars/1/abc123.webp?size=44") == nil)
local emojis = cdn
assert(emojis("https://cdn.discordapp.com/emojis/5.webp") == "https://cdn.discordapp.com/emojis/5.webp?animated=true")
assert(emojis("https://cdn.discordapp.com/emojis/5.webp?animated=true") == nil)
assert(emojis("https://cdn.discordapp.com/emojis/6.webp?size=48") == nil)
assert(emojis("https://cdn.discordapp.com/emojis/7.webp?size=48") == nil)
local collectibles = cdn
assert(
	collectibles("https://cdn.discordapp.com/media/v1/collectibles-shop/123/static")
		== "https://cdn.discordapp.com/media/v1/collectibles-shop/123/animated?animated=true"
)
assert(collectibles("https://cdn.discordapp.com/media/v1/collectibles-shop/123/animated?animated=true") == nil)
assert(overrides["6.14.1"] == true and overrides["6.15.1"] == 0 and overrides["6.11.1"] == true)
local decorations = cdn
assert(
	decorations("https://cdn.discordapp.com/avatar-decoration-presets/a_1.png?size=96&passthrough=false")
		== "https://cdn.discordapp.com/avatar-decoration-presets/a_1.png?size=96&passthrough=true"
)
assert(decorations("https://cdn.discordapp.com/avatar-decoration-presets/1.png?size=96") == nil)
local stickers = media
assert(
	stickers("https://media.discordapp.net/stickers/4.png?size=160&passthrough=false")
		== "https://media.discordapp.net/stickers/4.png?size=160&passthrough=true"
)
assert(stickers("https://media.discordapp.net/stickers/4.webp?size=160&quality=lossless") == nil)
local banners = cdn
assert(
	banners("https://cdn.discordapp.com/banners/9/a_f.png")
		== "https://cdn.discordapp.com/banners/9/a_f.png?animated=true"
)
values.servers = false
assert(banners("https://cdn.discordapp.com/banners/9/a_f.png") == nil)
assert(
	banners("https://cdn.discordapp.com/banners/8/a_f.png")
		== "https://cdn.discordapp.com/banners/8/a_f.png?animated=true"
)
values.avatars = false
assert(avatars("https://cdn.discordapp.com/avatars/1/a_abc123.webp?size=44") == nil)
values.gifs = false
changes.gifs()
assert(overrides["6.11.1"] == nil and overrides["6.14.1"] == true and refreshed == 1)
local spinning = "https://cdn.discordapp.com/emojis/5.webp"
local fn warm_up(level)
	taps["@thermalState"]({ arguments = { level = level } })
end
warm_up(1)
assert(cdn(spinning) == nil and overrides["6.14.1"] == nil and refreshed == 2)
warm_up(2)
assert(refreshed == 2)
warm_up(0)
assert(cdn(spinning) != nil and overrides["6.14.1"] == true and refreshed == 3)
values.pauseWhenWarm = false
warm_up(3)
assert(cdn(spinning) != nil and refreshed == 3)
print("always-animate ok")
