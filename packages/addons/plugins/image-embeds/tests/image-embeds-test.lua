local draw
local redrawn = {}
local intercepts = {}
local conversions = {}
local responded = {}
local released = {}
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
	messages = {
		layer = fn(func)
			draw = func
			return {
				redraw = fn(_, messages)
					redrawn[#redrawn + 1] = messages or "all"
				end,
			}
		end,
	},
	net = {
		HOLD = "hold",
		intercept = fn(spec)
			intercepts[#intercepts + 1] = spec
		end,
		respond = fn(id, response)
			responded[id] = response
		end,
		release = fn(id)
			released[id] = true
		end,
	},
	image = {
		convert = fn(url, func)
			conversions[#conversions + 1] = { url = url, fn = func }
		end,
	},
	base64 = { encode = |text| -> "b64:" .. text },
	json = {},
}
dofile(arg[1])
local fn show(message)
	return draw(message, { channel_id = "20" })
end

local fn svg_message()
	return {
		id = "10",
		channel_id = "20",
		attachments = {
			{ id = "30", filename = "logo.svg", size = 300, content_type = "image/svg+xml", url = "https://cdn.discordapp.com/attachments/20/30/logo.svg?ex=1&is=2&hm=3&", proxy_url = "https://media.discordapp.net/attachments/20/30/logo.svg?ex=1&is=2&hm=3&" },
			{ id = "31", filename = "photo.png", size = 300, content_type = "image/png", url = "https://cdn.discordapp.com/attachments/20/31/photo.png" },
		},
	}
end

local fn intercept_for(path)
	for _, spec in ipairs(intercepts) do
		if spec.request and path:match(spec.path) then
			return spec
		end
	end
	return nil
end

local first = svg_message()
assert(show(first) == nil, "nothing to rewrite before the picture is drawn")
assert(#conversions == 1 and conversions[1].url == first.attachments[1].url, "converts from the CDN url")
conversions[1].fn({ data = "PNG", width = 400, height = 200 })
assert(#redrawn == 1 and redrawn[1] == "10", "redraws the message once drawn")

local again = svg_message()
assert(show(again) == again, "rewrites a drawn attachment at once")
local picture = again.attachments[1]
assert(picture.height == 200 and picture.width == 400 and picture.filename == "logo.png" and picture.content_type == "image/png")
assert(again.attachments[2].filename == "photo.png")

local served = intercept_for("/attachments/20/30/logo.svg").request({ id = "r1", url = "https://media.discordapp.net/attachments/20/30/logo.svg?ex=1&is=2&hm=3&format=webp&width=400", path = "/attachments/20/30/logo.svg" })
assert(served.status == 200 and served.body_base64 == "b64:PNG" and served.headers["content-type"] == "image/png")

local held = intercept_for("/attachments/20/40/scan.TIFF").request({ id = "r2", url = "https://media.discordapp.net/attachments/20/40/scan.TIFF?ex=1&is=2&hm=3&width=50", path = "/attachments/20/40/scan.TIFF" })
assert(held == "hold")
assert(conversions[2].url == "https://cdn.discordapp.com/attachments/20/40/scan.TIFF?ex=1&is=2&hm=3", "fetches the signed CDN original")
conversions[2].fn(nil)
assert(released.r2 and not responded.r2, "lets a failed picture through")
assert(intercept_for("/attachments/20/40/scan.TIFF").request({ id = "r3", url = "https://media.discordapp.net/attachments/20/40/scan.TIFF", path = "/attachments/20/40/scan.TIFF" }) == nil)

local heic = intercept_for("/attachments/20/50/photo.heic").request({ id = "r4", url = "https://media.discordapp.net/attachments/20/50/photo.heic?ex=1&is=2&hm=3&format=webp", path = "/attachments/20/50/photo.heic" })
assert(heic == "hold" and conversions[3].url == "https://media.discordapp.net/attachments/20/50/photo.heic?ex=1&is=2&hm=3&format=png", "HEIC goes through Discord's media proxy")
conversions[3].fn({ data = "HEIC", width = 64, height = 48 })
assert(responded.r4.body_base64 == "b64:HEIC")

local big = { id = "11", channel_id = "20", attachments = { { id = "60", filename = "huge.svg", size = 3 * 1024 * 1024, url = "https://cdn.discordapp.com/attachments/20/60/huge.svg" } } }
show(big)
assert(#conversions == 3, "skips SVGs over 2 MB")

print("image-embeds ok")
