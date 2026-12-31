local patcher
local refreshes = 0
local values = { friendRequests = true, messageRequests = true }
local listeners = {}
local views = {}
local counts = { relationships = 1, private_channels = 1 }
local labels = { [10] = "4 mentions" }
astral = {
	PatchNodeType = { Text = "text" },
	i18n = { t = |key| -> key },
	settings = {
		values = values,
		switch = fn() end,
		on_change = fn(key, func)
			listeners[key] = func
		end,
	},
	live = fn(options)
		views[options.from] = options
		return { count = || -> counts[options.from] }
	end,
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

assert(views.relationships.where({ type = "incoming" }) and not views.relationships.where({ type = "friend" }))
assert(views.private_channels.where({ is_message_request = true }) and views.private_channels.where({ is_spam = true }))
assert(not views.private_channels.where({ type = 1 }))

counts.relationships = 3
views.relationships.on_change({})
assert(refreshes == 1, "a new request redraws the count")
assert(badge().hidden, "counts what is there now")
counts.relationships = 1

labels[10] = "1 mention"
assert(badge().hidden, "hides the badge when only requests made it")
print("no-pending-count ok")
