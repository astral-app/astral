local AVATAR <const> = "Avatar"
local BANNER <const> = "profile-banner-color"
local AVATAR_URL <const> = "https://cdn.discordapp.com/avatars/1/a.webp?size=160"
local BANNER_URL <const> = "https://cdn.discordapp.com/banners/1/b.webp?size=600&animated=true"
local HEADER <const> = { node = 5 }

local pictures = { [AVATAR] = AVATAR_URL, [BANNER] = BANNER_URL }
local listeners = {}
local inserts = {}
local patches = {}
local presses = {}
local toasts = {}
local shared = {}
local files = {}
local timers = {}
local clock = 0
local can_press = true
local is_saved = true
local user = { id = "1", avatar = "account" }
astral = {
	InsertNodeType = { View = "view", Image = "image" },
	Justify = { End = "end" },
	i18n = { t = |key| -> key },
	time = {
		now_ms = || -> clock,
		after = fn(_ms, func)
			timers[#timers + 1] = func
		end,
	},
	text = { truncate = |text, limit| -> text:sub(1, limit) },
	discord = {
		user = |id| -> id == "1" and user or nil,
		avatar_url = |found, options| -> $"https://cdn.discordapp.com/avatars/{found.id}/{found.avatar}.webp?size={options.size}{options.animated and "&animated=true" or ""}",
	},
	ui = {
		media_under = |id| -> { pictures[id] },
		on = fn(_id, event, func)
			listeners[event] = func
		end,
		insert = fn(target, func, on_press)
			inserts[type(target) == "table" and target.id or target] = { build = func, press = on_press }
		end,
		patch = fn(selector, func)
			local patch = { selector = selector, func = func }
			patch.remove = fn()
				patch.is_removed = true
			end
			patches[#patches + 1] = patch
			return patch
		end,
		press = fn(id)
			presses[#presses + 1] = id
			if can_press then
				listeners.press()
			end
			return can_press
		end,
		toast = fn(text)
			toasts[#toasts + 1] = text
		end,
		share = fn(url)
			shared[#shared + 1] = url
		end,
		share_file = fn(url, name, done)
			files[#files + 1] = { url = url, name = name }
			done(is_saved)
		end,
	},
}
dofile(arg[1])

local banner, header = inserts[BANNER], inserts["viewer-header"]

local fn viewer_image(url)
	local patch = patches[#patches]
	local source = patch.selector.source
	assert(url:startswith(source), "looks for the picture Discord's viewer shows")
	return patch.func({ key = url:sub(#source + 1) })
end

local fn wait()
	clock += 5000
	for timers as timer do
		timer()
	end
	timers = {}
end

assert(header.build(HEADER) == nil, "adds no buttons to the viewer for other media")
wait()

local cover = banner.build()
assert(cover.action == BANNER and cover.label == "VIEW_BANNER", "the banner can be tapped")
assert(cover.children[1].action == AVATAR, "the half of the avatar over it opens the avatar")
assert(not cover.absolute, "an absolute view takes taps before the buttons Discord draws over the banner")

banner.press(nil, BANNER)
assert(#presses == 1 and presses[1] == AVATAR, "opens Discord's viewer")
assert(#patches == 1, "the press it makes itself does not show the avatar")
local props = viewer_image("https://cdn.discordapp.com/avatars/1/a.webp?size=1024").props
assert(props.uri == "https://cdn.discordapp.com/banners/1/b.webp?size=4096&animated=true", "shows the banner at full size")
assert(props.scale == "fit" and props.animated == true, "shows all of an animated banner, moving")
assert(viewer_image(AVATAR_URL) == nil, "leaves the avatar on the profile alone")

local buttons = header.build(HEADER)
assert(buttons[1].label == "SHARE" and buttons[2].label == "SAVE", "adds both buttons to the viewer")
wait()
assert(#header.build(HEADER) == 2, "keeps the buttons while the viewer is open")
assert(header.build({ node = 6 }) == nil, "adds none to a viewer opened later for other media")

header.press(HEADER, "share")
assert(shared[1] == props.uri, "shares the link")
header.press(HEADER, "save")
assert(files[1].url == props.uri and files[1].name == "b.webp", "saves the file under its name")
assert(#toasts == 0, "says nothing when it worked")
is_saved = false
header.press(HEADER, "save")
assert(toasts[1] == "SAVE_FAILED", "says when it did not")

listeners.press()
assert(patches[1].is_removed, "forgets the banner")
assert(viewer_image("https://cdn.discordapp.com/avatars/1/a.webp?size=1024").props.uri:endswith("size=4096"), "an avatar opens at full size")
wait()

banner.press(nil, BANNER)
clock += 500
listeners.press()
assert(viewer_image("https://cdn.discordapp.com/avatars/1/a.webp?size=1024").props.uri:find("/avatars/", 1, true), "the avatar opens right after the banner was closed")
wait()
assert(#toasts == 1, "a press that arrived is no failure")

assert(listeners.longPress() == false, "holding an account avatar does nothing")
pictures[AVATAR] = "https://cdn.discordapp.com/guilds/3/users/1/avatars/s.webp?size=160"
assert(listeners.longPress() == true, "holding a server avatar opens the account avatar")
local account = patches[#patches].func({ key = "?size=1024" })
assert(account.props.uri == "https://cdn.discordapp.com/avatars/1/account.webp?size=4096", "at full size")
wait()
user.avatar = "a_moving"
listeners.longPress()
assert(patches[#patches].func({ key = "?size=1024" }).props.animated, "an animated account avatar moves")
wait()
user.avatar = nil
assert(listeners.longPress() == false, "an account without an avatar has nothing to open")

can_press = false
banner.press(nil, BANNER)
banner.press(nil, BANNER)
assert(#toasts == 1, "waits for the viewer")
wait()
assert(#toasts == 2 and toasts[2] == "FAILED" and patches[#patches].is_removed, "says when it does not open")
can_press = true

local count = #presses
local with_banner = pictures[BANNER]
pictures[BANNER] = nil
banner.press(nil, BANNER)
assert(#presses == count and banner.build().label == nil, "a plain color banner has nothing to open")
pictures[AVATAR] = nil
listeners.press()
assert(#presses == count, "neither has a default avatar")
pictures[BANNER] = with_banner
banner.press(nil, BANNER)
assert(#presses == count and toasts[#toasts] == "FAILED", "says that a banner beside a default avatar can't open")
