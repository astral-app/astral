local draw, send
astral = {
	messages = {
		layer = fn(func)
			draw = func
		end,
		hook = fn(hooks)
			send = hooks.send
		end,
	},
}
dofile(arg[1])

local LINK <const> = "https://example.com/cat.png"
local PICTURE <const> = "image"
local IMAGE <const> = { { type = PICTURE } }
local GIF <const> = { { type = "gifv" } }
local RICH <const> = { { type = "rich" } }
local SHOWN <const> = "\u{200b}" .. LINK

local fn content(text, embeds)
	local message = draw({ content = text, embeds = embeds })
	return message?.content
end

assert(content(LINK, IMAGE) == SHOWN, "shows the link of an image")
assert(content(LINK, GIF) == SHOWN, "shows the link of a GIF")
assert(content(" " .. LINK .. "\n", IMAGE) == SHOWN, "spaces around the link do not count")

local message = draw({ content = LINK, embeds = IMAGE })
assert(#message.embeds == 1, "keeps the picture")

assert(content(SHOWN, IMAGE) == nil, "a link shown already is left alone")
assert(content(LINK, RICH) == nil, "Discord shows the link of any other embed itself")
assert(content(LINK, {}) == nil, "leaves a link without an embed")
assert(content(LINK, nil) == nil, "leaves a message without embeds")
assert(content($"look {LINK}", IMAGE) == nil, "leaves a link with text, which Discord shows")
assert(content($"<{LINK}>", IMAGE) == nil, "leaves a link in angle brackets")
assert(content(nil, IMAGE) == nil, "leaves a message without text")

local fn sent(text, operation)
	return send({ content = text }, { operation = operation })?.content
end
assert(sent(SHOWN, "edit") == LINK, "an edit goes out without the hidden character")
assert(sent(SHOWN .. " and more", "edit") == LINK .. " and more", "an edit keeps what you added")
assert(sent(LINK, "edit") == nil, "leaves other edits alone")
assert(sent("\u{200b}hi", "edit") == nil, "leaves a character you typed yourself")
assert(sent(SHOWN, "create") == nil, "leaves new messages alone")
