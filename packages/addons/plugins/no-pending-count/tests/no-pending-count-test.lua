local patcher
local gateway
local refreshes = 0
local values = { friendRequests = true, messageRequests = true }
local listeners = {}
local stored = {
	relationships = { { key = "1", value = { id = "1", type = 3 } }, { key = "2", value = { id = "2", type = 1 } } },
	channels = { { key = "0:5", value = { id = "5", is_message_request = true } } },
}
local labels = { [10] = "4 mentions" }
astral = {
	PatchNodeType = { Text = "text" },
	Event = { Gateway = "gateway" },
	i18n = { t = |key| -> key },
	settings = {
		values = values,
		switch = fn() end,
		on_change = fn(key, func)
			listeners[key] = func
		end,
	},
	discord = { stored_scan = |table_name| -> stored[table_name] },
	events = {
		on = fn(_, func)
			gateway = func
		end,
	},
	ui = {
		patch = fn(_, func)
			patcher = func
		end,
		node = |id| -> labels[id] and { label = labels[id], children = {} },
		refresh = fn()
			refreshes += 1
		end,
	},
}
dofile(arg[1])

local fn badge()
	return patcher({ node = 10 })
end

assert(badge().label.text == "2", "takes friend and message requests off the bell count")
values.messageRequests = false
assert(badge().label.text == "3", "keeps message requests when that switch is off")
values.friendRequests = false
assert(badge() == nil, "leaves the count alone with both switches off")
values.friendRequests, values.messageRequests = true, true

gateway({ type = astral.DispatchType.Ready, data = { relationships = { { id = "7", type = 3 }, { id = "8", type = 3 } }, private_channels = {} } })
assert(badge().label.text == "2", "READY replaces the stored requests")
gateway({ type = astral.DispatchType.RelationshipRemove, data = { id = "7" } })
gateway({ type = astral.DispatchType.RelationshipAdd, data = { id = "9", type = 1 } })
assert(badge().label.text == "3", "tracks requests as they come and go")

refreshes = 0
for index = 1, 20 do
	gateway({ type = astral.DispatchType.ChannelUpdate, data = { id = $"c{index}" } })
end
assert(refreshes == 0, "an ordinary channel redraws nothing")
gateway({ type = astral.DispatchType.ChannelCreate, data = { id = "c1", is_message_request = true } })
assert(refreshes == 1, "a new request redraws the count")
gateway({ type = astral.DispatchType.ChannelDelete, data = { id = "c1" } })
assert(refreshes == 2, "a request that is gone redraws the count")

labels[10] = "1 mention"
assert(badge().hidden, "hides the badge when only requests made it")
print("no-pending-count ok")
