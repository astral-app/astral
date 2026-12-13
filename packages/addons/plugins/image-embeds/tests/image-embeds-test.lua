local gateway = nil
local intercepts = {}
local conversions = {}
local dispatched = {}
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
	Event = { Gateway = "gateway" },
	events = {
		on = fn(_, func)
			gateway = func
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
	gateway = {
		dispatch = fn(kind, data)
			dispatched[#dispatched + 1] = { kind = kind, data = data }
		end,
	},
	json = {},
}
dofile(arg[1])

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
assert(gateway({ type = astral.DispatchType.MessageCreate, data = first }) == nil, "nothing to rewrite before the picture is drawn")
assert(#conversions == 1 and conversions[1].url == first.attachments[1].url, "converts from the CDN url")
conversions[1].fn({ data = "PNG", width = 400, height = 200 })
assert(#dispatched == 1 and dispatched[1].kind == astral.DispatchType.MessageUpdate, "redraws the message once drawn")
local redrawn = dispatched[1].data.attachments[1]
assert(redrawn.content_type == "image/png" and redrawn.width == 400 and redrawn.filename == "logo.png")
assert(dispatched[1].data.attachments[2].content_type == "image/png" and dispatched[1].data.attachments[2].filename == "photo.png")

local again = svg_message()
assert(gateway({ type = astral.DispatchType.MessageUpdate, data = again }) == again, "rewrites a drawn attachment at once")
assert(again.attachments[1].height == 200)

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
gateway({ type = astral.DispatchType.MessageCreate, data = big })
assert(#conversions == 3, "skips SVGs over 2 MB")

print("image-embeds ok")
