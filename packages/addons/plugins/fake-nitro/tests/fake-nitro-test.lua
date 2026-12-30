local folder = arg[1]:match("(.*/)") or "./"
astral = { json = { array = || -> {} } }
local links = dofile(folder .. "lib/links.lua")
local themes = dofile(folder .. "lib/themes.lua")

local fn same(actual, expected, what)
	assert(actual == expected, $"{what}: got {actual}, expected {expected}")
end

local fn options(hyperlink, size)
	return { size = size or 48, hyperlink = hyperlink, usable = |id| -> id == "1" }
end

local content, converted = links.replace_emojis(
	"**hi** <:remote:2> there\n> <a:party:3>!",
	options(true)
)
same(
	content,
	"**hi** [remote](https://cdn.discordapp.com/emojis/2.webp?size=48&name=remote) there\n"
		.. "> [party](https://cdn.discordapp.com/emojis/3.webp?size=48&name=party&animated=true)!",
	"replaces unusable emojis in place"
)
same(table.concat(converted, ","), "2,3", "lists what became links")
content, converted = links.replace_emojis(" <:local:1> <:missing:9> ", options(false))
same(
	content,
	" <:local:1> https://cdn.discordapp.com/emojis/9.webp?size=48&name=missing ",
	"keeps usable emojis"
)
content, converted = links.replace_emojis("<:local:1> plain", options(false))
same(content, "<:local:1> plain", "leaves usable text alone")
same(#converted, 0, "converts nothing usable")
same(
	links.replace_emojis("a<:remote:2>b", options(false)),
	"a https://cdn.discordapp.com/emojis/2.webp?size=48&name=remote b",
	"separates raw links from text"
)
same(
	links.replace_emojis("<:remote:2><a:party:3>", options(false)),
	"https://cdn.discordapp.com/emojis/2.webp?size=48&name=remote "
		.. "https://cdn.discordapp.com/emojis/3.webp?size=48&name=party&animated=true",
	"separates raw links from each other"
)
same(
	links.replace_emojis("<:a_b:2>", options(true)),
	"[a_b](https://cdn.discordapp.com/emojis/2.webp?size=48&name=a_b)",
	"names the link"
)
same(
	links.replace_emojis("<:x:2>", options(false, 64)),
	"https://cdn.discordapp.com/emojis/2.webp?size=64&name=x",
	"uses the chosen size"
)

local known = {
	["10"] = { name = "Wave", format_type = 1, pack_id = "p" },
	["11"] = { name = "Home", format_type = 2, guild_id = "home" },
	["12"] = { name = "Away Sticker", format_type = 4, guild_id = "away" },
	["13"] = { name = "Gone", format_type = 1, guild_id = "home", available = false },
	["14"] = { name = "Lottie", format_type = 3, guild_id = "away" },
}
local fn plan(ids, guild, hyperlink)
	local picked = {}
	for index, id in ipairs(ids) do
		picked[index] = { id = id, sticker = known[id] }
	end
	return links.plan_stickers(picked, { guild = guild, size = 160, hyperlink = hyperlink })
end
same(plan({ "10", "11" }, "home").kind, "native", "usable stickers stay stickers")
same(plan({ "404" }).kind, "native", "unknown stickers are left to Discord")
same(
	plan({ "11", "12", "10" }, "home").content,
	"https://media.discordapp.net/stickers/11.png?size=160&name=Home "
		.. "https://media.discordapp.net/stickers/12.gif?size=160&name=Away%20Sticker "
		.. "https://media.discordapp.net/stickers/10.png?size=160&name=Wave",
	"sends every pick as links in order"
)
same(
	plan({ "11" }, nil, true).content,
	"[Home](https://media.discordapp.net/stickers/11.png?size=160&name=Home)",
	"hyperlinks a sticker"
)
same(plan({ "13" }, "home").kind, "links", "an unavailable sticker becomes a link")
same(plan({ "12", "14" }, "home").kind, "unsupported", "Lottie stickers have no picture to link")

local seen
local fn show(message, off)
	seen = { emojis = {}, stickers = {} }
	return links.show(message, {
		emojis = off != "emojis",
		stickers = off != "stickers",
		emoji = |id| -> id == "5" and { name = "stored", animated = true } or nil,
		sticker = |id| -> id == "12" and known["12"] or nil,
		on_emoji = fn(id)
			seen.emojis[id] = true
		end,
		on_sticker = fn(id)
			seen.stickers[id] = true
		end,
	})
end
local fn text(written)
	local message = { content = written }
	show(message)
	return message.content
end
local EMOJI = "https://cdn.discordapp.com/emojis/2.webp?size=48&name=remote"
same(text($"hi [remote]({EMOJI})!"), "hi <:remote:2>!", "a hyperlink becomes an emoji")
same(text($"{EMOJI} {EMOJI}&animated=true"), "<:remote:2> <a:remote:2>", "bare links become emojis")
same(text($"<{EMOJI}>"), "<:remote:2>", "a link without a preview becomes an emoji")
same(
	text("https://cdn.discordapp.com/emojis/5.png"),
	"<a:stored:5>",
	"the cached name and animation win"
)
same(
	text("https://cdn.discordapp.com/emojis/6.gif"),
	"<a:emoji:6>",
	"a nameless link still becomes an emoji"
)
same(
	text("https://cdn.discordapp.com/emojis/6.png?name=a%20b"),
	"<:a_b:6>",
	"names stay valid markup"
)
same(
	text($"`{EMOJI}` ```\n{EMOJI}\n``` {EMOJI}"),
	$"`{EMOJI}` ```\n{EMOJI}\n``` <:remote:2>",
	"code stays code"
)
same(text($"it`s {EMOJI}"), "it`s <:remote:2>", "a lone backtick is not code")
same(
	text("[a](https://example.com/emojis/2.webp) https://discord.com"),
	"[a](https://example.com/emojis/2.webp) https://discord.com",
	"other links stay"
)

local IMAGE_EMBED = "image"
local message = {
	content = "look [Away](https://media.discordapp.net/stickers/12.gif?size=160&name=Away) [remote]("
		.. EMOJI .. ")",
	embeds = {
		{
			type = IMAGE_EMBED,
			url = "https://media.discordapp.net/stickers/12.gif?size=160&name=Away",
		},
		{ type = IMAGE_EMBED, url = "https://media.discordapp.net/stickers/20.png?name=Other" },
		{ type = IMAGE_EMBED, url = EMOJI },
		{ type = IMAGE_EMBED, url = "https://cdn.discordapp.com/emojis/77.webp" },
		{ type = "rich", url = "https://example.com" },
	},
}
assert(show(message), "says it changed the message")
same(message.content, "look  <:remote:2>", "the sticker link leaves the text")
same(#message.embeds, 2, "drops the previews of what is shown for real")
same(
	message.sticker_items[1].name .. message.sticker_items[1].format_type,
	"Away Sticker4",
	"uses the known sticker"
)
same(
	message.sticker_items[2].id .. message.sticker_items[2].format_type,
	"202",
	"reads a sticker from its preview"
)
assert(seen.emojis["2"] and seen.stickers["12"], "remembers what is fake")
assert(not show({ content = "plain", embeds = {} }), "leaves other messages alone")
assert(not show({ content = EMOJI }, "emojis"), "emojis can stay links")
assert(
	not show({ content = "https://media.discordapp.net/stickers/12.gif" }, "stickers"),
	"stickers can stay links"
)

local fn proto(number, bytes)
	return string.char(number << 3 | 2, #bytes) .. bytes
end
local fn appearance(client_theme)
	return proto(13, string.char(1 << 3, 1) .. client_theme)
end
same(
	themes.picked(appearance(proto(3, proto(2, string.char(1 << 3, 16))))),
	16,
	"reads the picked theme"
)
same(themes.picked(appearance("")), themes.NONE, "a plain theme turns it off")
same(themes.picked(appearance(proto(3, proto(2, "")))), 0, "the first preset is an empty wrapper")
same(themes.picked(proto(11, "x")), nil, "other settings say nothing about the theme")
same(themes.picked("\x6A\xFF"), nil, "broken settings are ignored")
local developer_mode = string.char(2 << 3, 1)
local other_settings = proto(11, "x")
local long_setting = proto(9, string.rep("y", 100)) .. proto(10, string.rep("z", 100))
local preset_theme = proto(3, proto(2, string.char(1 << 3, 16)))
same(
	themes.without_preset(other_settings .. appearance(developer_mode .. preset_theme)),
	other_settings .. appearance(developer_mode),
	"another appearance setting is sent without the theme"
)
local long = themes.without_preset(
	"\x6A\xD4\x01" .. string.char(1 << 3, 1) .. long_setting .. preset_theme
)
same(long, "\x6A\xCE\x01" .. string.char(1 << 3, 1) .. long_setting, "long settings keep their length")
for _, id in ipairs({ 0, 15 }) do
	local preset = themes.find(id)
	same(
		themes.picked(themes.shown_over(appearance(""), preset)),
		id,
		$"{preset.name} shows over settings without it"
	)
end
same(themes.find(15).name, "Under the Sea", "finds a theme")
