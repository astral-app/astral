local strings = {}
local patches, gateway, intercepts, listeners = {}, nil, {}, {}
local subscriptions, followed = 0, nil
local placeholder
package.loaded["lib.server-themes"] = true
local values = {}
astral = {
	i18n = {
		t = |key| -> key,
	},
	log = fn() end,
	settings = {
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
		section = fn()
			return { switch = fn() end, text = fn() end }
		end,
		on_change = fn(key, func)
			listeners[key] = func
		end,
		while_on = fn(keys, func)
			local stop
			local fn follow()
				local is_on = false
				for _, key in ipairs(keys) do
					is_on = is_on or values[key] == true
				end
				if is_on and not stop then
					stop = {}
					func({
						own = fn(_, registration)
							stop[#stop + 1] = || -> registration:remove()
						end,
						on = fn(_, event, callback, types)
							local subscription = astral.events.on(event, callback, types)
							stop[#stop + 1] = || -> astral.events.off(subscription)
						end,
					})
				elseif stop and not is_on then
					for _, undo in ipairs(stop) do
						undo()
					end
					stop = nil
				end
			end
			for _, key in ipairs(keys) do
				local before = listeners[key]
				listeners[key] = fn()
					follow()
					if before then
						before()
					end
				end
			end
			follow()
		end,
	},
	Target = { ComposerPlaceholder = "composer.placeholder" },
	ui = {
		relabel = fn(target, func)
			assert(target == "composer.placeholder")
			placeholder = func
		end,
		patch = fn(selector, func)
			if selector.string then
				strings[selector.string] = selector.label or selector.text_suffix
			end
			local name = selector.id or selector.source or $"label:{selector.label}"
			patches[name .. (selector.path or "")] = func
		end,
	},
	events = {
		on = fn(_, func, types)
			gateway, followed = func, types
			subscriptions += 1
			return subscriptions
		end,
		off = fn()
			gateway = nil
		end,
	},
	net = {
		intercept = fn(definition)
			intercepts[#intercepts + 1] = definition
			return {
				remove = fn()
					for index, known in ipairs(intercepts) do
						if known == definition then
							table.remove(intercepts, index)
							return
						end
					end
				end,
			}
		end,
	},
	json = {
		decode = |text| -> load($"return {text}")(),
		encode = |value| -> value,
		array = |value| -> value or {},
		null = 0 / 0,
	},
}
dofile(arg[1])
local fn follows(id, key, default)
	local rule = patches[id]
	local condition = rule.when[1]
	return rule.hidden and #rule.when == 1 and condition.setting == key and condition.is == true and condition.default == default
end
assert(patches["composer.gift"].when[1].default == true)
assert(follows("guild.action:server_boosts", "serverBoosts", false))
assert(follows("guild.action:premium_progress_bar", "boostGoal", false))
assert(follows("guild-premium-progress-bar", "boostGoal", false))
assert(patches["happening-now"] == nil)
assert(follows("label:Quests", "quests", false))
assert(strings.QUESTS == "Quests" and strings.PREMIUM == "Nitro", "names the Discord string behind each label")
assert(strings.USER_PROFILE_ACCOUNT_POPOUT_ORBS_MENU_ITEM_LABEL == " Orbs")
assert(follows("profile-scroll^^", "voiceCall", false), "hides the Call button on profiles too")
assert(follows("https://cdn.discordapp.com/clan-badges/^", "serverTags", false), "hides server tags at once")

local fn change(key, value)
	values[key] = value
	listeners[key]()
end
-- astral encodes a number JSON cannot hold as null.
local fn is_null(value)
	return value != value
end

assert(gateway == nil and #intercepts == 0, "follows no events or requests while every decoration is shown")
change("avatarDecorations", true)
change("serverTags", true)
assert(subscriptions == 1, "follows events once")

local fn person()
	return { username = "a", avatar_decoration_data = {}, primary_guild = {}, collectibles = {} }
end
local fn check(user, message)
	assert(is_null(user.avatar_decoration_data) and is_null(user.primary_guild), message)
	assert(type(user.collectibles) == "table", "keeps what is not switched off")
end

local stripped = gateway({
	type = astral.DispatchType.MessageCreate,
	data = { author = person(), mentions = { person() }, referenced_message = { author = person() } },
})
check(stripped.author, "clears the author")
check(stripped.mentions[1], "clears mentions")
check(stripped.referenced_message.author, "clears the author of the message replied to")

local ready = gateway({
	type = astral.DispatchType.Ready,
	data = { user = person(), users = { person() }, merged_members = { { { joined_at = "x", avatar_decoration_data = {} } } } },
})
check(ready.user, "clears your own decorations")
check(ready.users[1], "clears the people Discord starts with")
assert(is_null(ready.merged_members[1][1].avatar_decoration_data), "clears server decorations")

local supplemental = gateway({
	type = astral.DispatchType.ReadySupplemental,
	data = { lazy_private_channels = { { recipients = { person() } } } },
})
check(supplemental.lazy_private_channels[1].recipients[1], "clears the people in direct messages")

local list = gateway({
	type = "GUILD_MEMBER_LIST_UPDATE",
	data = { ops = { { items = { { group = {} }, { member = { user = person() } } } } } },
})
check(list.ops[1].items[2].member.user, "clears the member list")
check(gateway({ type = astral.DispatchType.UserUpdate, data = person() }), "clears a changed user")

local guild = { joined_at = "x", clan = {}, members = {} }
assert(gateway({ type = astral.DispatchType.GuildCreate, data = guild }) == nil and guild.clan, "leaves the server itself alone")
assert(gateway({ type = astral.DispatchType.MessageCreate, data = { author = { username = "a" } } }) == nil, "changes nothing without decorations")
assert(table.contains(followed, "INITIAL_GUILD") and table.contains(followed, astral.DispatchType.Ready), "follows the first events")

local fn intercept(route)
	for intercepts as definition do
		if route:match(definition.path) then
			return definition.response
		end
	end
	error($"nothing answers {route}")
end
local fn answered(route, json, status = 200)
	assert(intercept($"/api/v9/{route}")({}, { status = status, json = json }) == nil, "changes the answer in place")
	return json
end
local fn messages()
	return { { author = { username = "a", avatar_decoration_data = {} } } }
end
for _, route in ipairs({ "channels/1/messages", "users/@me/mentions" }) do
	assert(is_null(answered(route, messages())[1].author.avatar_decoration_data), route)
end
local pins = answered("channels/1/messages/pins", {
	items = { { message = { author = { avatar_decoration_data = {} } } } },
	has_more = false,
})
assert(is_null(pins.items[1].message.author.avatar_decoration_data), "clears pinned messages")
local search = answered("guilds/1/messages/search", {
	total_results = 1,
	messages = { { { author = { avatar_decoration_data = {} } } } },
})
assert(is_null(search.messages[1][1].author.avatar_decoration_data), "clears search results")
assert(not is_null(answered("channels/1/messages", messages(), 403)[1].author.avatar_decoration_data), "leaves an error alone")
assert(intercept("/api/v9/channels/1/messages")({}, { status = 200 }) == nil, "leaves an answer alone that does not fit")

change("profileFrames", true)
change("badges", true)
local profile = answered("users/1/profile", {
	badges = { { id = "x" } },
	user = { username = "a", collectibles = {} },
	user_profile = { collectibles = { { type = 1 } } },
})
assert(is_null(profile.user_profile.collectibles) and type(profile.user.collectibles) == "table", "tells frames from nameplates")
assert(type(profile.badges) == "table" and #profile.badges == 0, "clears badges, which sit beside the user")

for _, key in ipairs({ "avatarDecorations", "serverTags", "badges" }) do
	change(key, false)
end
assert(gateway == nil and #intercepts == 1, "only reads profiles while frames alone are hidden")
change("profileFrames", false)
assert(#intercepts == 0, "stops reading requests once every decoration is shown again")
assert(placeholder() == nil, "keeps Discord's placeholder by default")
values.placeholder = "  Say something  "
assert(placeholder() == "Say something", "shows your own placeholder")
values.placeholder = "   "
assert(placeholder() == nil, "keeps Discord's placeholder when yours is blank")

-- Discord's first event on a busy account, with every decoration hidden. astral allows 200,000
-- instructions for one callback.
for _, key in ipairs({ "avatarDecorations", "nameplates", "profileEffects", "badges", "serverTags", "displayNameStyles" }) do
	change(key, true)
end
local crowd = {}
for index = 1, 10000 do
	crowd[index] = person()
end
local COUNTED <const> = 1000
local instructions = 0
local counts <const> = debug.sethook ~= nil
if counts then
	debug.sethook(fn() instructions += COUNTED end, "", COUNTED)
end
gateway({ type = astral.DispatchType.Ready, data = { users = crowd } })
if counts then
	debug.sethook()
	assert(instructions > 0 and instructions < 160000, $"a busy account takes {instructions} instructions")
end
assert(is_null(crowd[1].primary_guild) and type(crowd[10000].primary_guild) == "table", "leaves the rest as it is")
print("declutter ok")
