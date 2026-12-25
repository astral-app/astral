local build
local media = {
	["picked://p1"] = { size = 2812524, duration = 0, type = astral.PickedMediaType.Image },
	["picked://p2"] = { size = 132680, duration = 4.5, type = astral.PickedMediaType.Video },
	["picked://p3"] = { size = 0, duration = 0, type = astral.PickedMediaType.Image },
	["picked://p4"] = { size = 512, duration = 0, type = astral.PickedMediaType.Image },
}
astral = {
	i18n = {
		t = |key| -> key == "BYTES" and "Bytes" or key,
	},
	media = {
		picked = |uri| -> media[uri],
	},
	ui = {
		insert = fn(selector, func)
			assert(selector == "image:picked://")
			build = func
		end,
	},
}
dofile(arg[1])

local fn label(key, parent)
	local node = build({ id = $"image:picked://{key}", key = key, parent_id = parent, type = astral.PatchNodeType.Image })
	return node and node.type == astral.InsertNodeType.View and node.children[1].text
end

assert(label("p1", "media-tile-7") == "2.68 MB", label("p1", "media-tile-7"))
assert(label("p2", "media-tile-7") == "129.57 KB", label("p2", "media-tile-7"))
assert(label("p3", "media-tile-7") == "0 Bytes", label("p3", "media-tile-7"))
assert(label("p4", "media-tile-7") == "512 Bytes", label("p4", "media-tile-7"))
assert(label("p9", "media-tile-7") == nil)
assert(label("p1", "message.attachments") == nil)
assert(label("p1") == nil)
