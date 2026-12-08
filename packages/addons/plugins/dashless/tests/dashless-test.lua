local enabled = true
local relabels = {}

astral = {
	Target = {
		ChannelName = "channel.name",
		ComposerPlaceholder = "composer.placeholder",
	},
	i18n = { t = function(k) return k end },
	settings = {
		switch = function() end,
		get = function(k, def) if k == "enabled" then return enabled end return def end,
	},
	ui = {
		relabel = function(target, fn)
			relabels[target] = fn
		end,
	},
}

dofile(arg[1])

assert(relabels["channel.name"]({ text = "miyu-bot-chat" }) == "miyu bot chat")
assert(relabels["channel.name"]({ text = "general" }) == nil)
assert(relabels["composer.placeholder"]({ text = "Message #miyu-bot-chat" }) == "Message #miyu bot chat")
assert(relabels["composer.placeholder"]({ text = "Message @some-user" }) == nil)

enabled = false
assert(relabels["channel.name"]({ text = "miyu-bot-chat" }) == nil)
assert(relabels["composer.placeholder"]({ text = "Message #miyu-bot-chat" }) == nil)
