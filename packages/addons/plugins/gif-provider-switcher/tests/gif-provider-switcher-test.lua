local intercepts, network, responded = {}, {}, nil
local values = {}
local fn waiting(ask)
	return ask and fn(request)
		local returned, answer
		coroutine.wrap(fn()
			answer = ask(request)
			returned = true
			responded = answer and { id = request.id, response = answer }
		end)()
		return returned and answer or (not returned and "hold" or nil)
	end
end
astral = {
	await = fn(start, options)
		local task = coroutine.running()
		start(options, |response| -> coroutine.resume(task, response))
		return coroutine.yield()
	end,
	i18n = {
		t = fn(key)
			local strings = {}
			return strings[key] or key
		end,
	},
	log = fn() end,
	settings = {
		get = |key, fallback| -> values[key] or fallback,
		option = |value| -> value,
		section = fn()
			return { choice = fn() end }
		end,
	},
	json = {
		array = || -> {},
		encode = |value| -> value,
		decode = || -> nil,
	},
	Color = {},
	InsertNodeType = {},
	Align = {},
	Justify = {},
	ui = {
		insert = fn() end,
		node = fn() end,
		refresh = fn() end,
	},
	net = {
		HOLD = "hold",
		intercept = fn(definition)
			intercepts[definition.path] = { request = waiting(definition.request) }
		end,
		request = fn(options, func)
			network = { url = options.url, callback = func }
		end,
	},
}
dofile(arg[1])
local search = intercepts["^/api/v%d+/gifs/search$"]
assert(
	search.request({ id = "1", url = "https://discord.com/api/v9/gifs/search?q=happy+cat&media_format=mp4" }) == "hold"
)
assert(network.url:find("api.tenor.com", 1, true) and network.url:find("q=happy%20cat", 1, true))
network.callback({
	status = 200,
	json = {
		results = {
			{
				id = "t1",
				itemurl = "https://tenor.com/t1",
				media = { { gif = { url = "https://g/1.gif" }, tinymp4 = { url = "https://g/1.mp4", dims = { 10, 20 } } } },
			},
		},
	},
})
assert(
	responded.id == "1"
		and responded.response.body[1].src == "https://g/1.mp4"
		and responded.response.body[1].width == 10
)
local suggest = intercepts["^/api/v%d+/gifs/suggest$"]
assert(suggest.request({ id = "3", url = "https://discord.com/api/v9/gifs/suggest?q=ca&locale=en-US" }) == "hold")
assert(network.url:find("search_suggestions", 1, true) and network.url:find("locale=en_US", 1, true))
network.callback({ status = 200, json = { results = { "cats", "cat love" } } })
assert(responded.id == "3" and responded.response.body[2] == "cat love")
local trending = intercepts["^/api/v%d+/gifs/trending$"]
assert(trending.request({ id = "4", url = "https://discord.com/api/v9/gifs/trending?locale=en-US" }) == "hold")
assert(network.url:find("categories", 1, true))
network.callback({ status = 200, json = { tags = { { searchterm = "sleepy", image = "https://t/s.gif" } } } })
assert(responded.response.body.categories[1].name == "sleepy" and responded.response.body.gifs[1].src == "https://t/s.gif")
network = nil
assert(trending.request({ id = "5", url = "https://discord.com/api/v9/gifs/trending" }).status == 200)
assert(network == nil and responded.id == "5")
local integration = intercepts["^/api/v%d+/integrations/[^/]+/search$"]
assert(integration.request({ id = "6", url = "https://discord.com/api/v9/integrations/tenor/search?query=dog" }) == "hold")
assert(network.url:find("q=dog", 1, true))
values.provider = "giphy"
assert(search.request({ id = "7", url = "https://discord.com/api/v9/gifs/search?q=x&media_format=tinywebp" }) == "hold")
network.callback({
	status = 200,
	json = {
		data = {
			{
				id = "g1",
				url = "https://giphy.com/g1",
				images = { original = { url = "https://g/o.gif" }, fixed_height = { webp = "https://g/f.webp", width = "200", height = "100" } },
			},
		},
	},
})
assert(responded.response.body[1].src == "https://g/f.webp" and responded.response.body[1].width == 200)
values.provider = "discord"
assert(search.request({ id = "2", url = "https://discord.com/api/v9/gifs/search?q=x" }) == nil)
print("gif-provider-switcher ok")
