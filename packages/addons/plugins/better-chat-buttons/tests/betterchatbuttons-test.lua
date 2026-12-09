local patches, state, switches = {}, {}, {}
local relabel, send_insert
local empty_without_send = true

astral = {
	i18n = { t = fn(key) return key end },
	Target = { ComposerPlaceholder = "composer.placeholder" },
	InsertNodeType = { View = "view", Image = "image" },
	Justify = { Center = "center" },
	Align = { Center = "center" },
	settings = {
		section = fn(section)
			return {
				switch = fn(_section, key, _title, default)
					assert(section == "SECTION" and default == false)
					switches[#switches + 1] = key
				end,
				text = fn(_section, key, _title, default, options)
					assert(section == "PLACEHOLDER_SECTION" and key == "placeholder")
					assert(default == "" and options.max_length == 255)
				end,
			}
		end,
		get = fn(key, fallback)
			local value = state[key]
			if value == nil then
				return fallback
			end
			return value
		end,
	},
	ui = {
		patch = fn(selector, callback)
			patches[selector.id or selector.label] = callback
		end,
		insert = fn(selector, build, on_press)
			assert(selector.id == "composer.expressions" and selector.path == "^^^")
			assert(on_press == nil)
			send_insert = build
		end,
		can_send_staged = fn()
			return empty_without_send
		end,
		relabel = fn(target, callback)
			assert(target == astral.Target.ComposerPlaceholder)
			relabel = callback
		end,
	},
}

dofile(arg[1])

assert(table.concat(switches, ",") == "hideApps,hideGift,hideEmoji,hideVoice,alwaysShowSend")
for id, setting in pairs({
	["composer.attachments"] = "hideApps",
	["composer.gift"] = "hideGift",
	["composer.expressions"] = "hideEmoji",
	["composer.emoji"] = "hideEmoji",
	["Record Voice Message"] = "hideVoice",
}) do
	local patch = patches[id]
	assert(patch({ id = id }) == nil)
	state[setting] = true
	assert(patch({ id = id }).hidden == true)
	assert(patch({ id = id .. ".other" }) == nil)
	state[setting] = false
	assert(patch({ id = id }) == nil)
end

state.hideEmoji = true
assert(patches["Open emoji picker"]().hidden == true)
state.hideVoice = true
assert(patches["Record Voice Message"]({ id = "send" }) == nil)
assert(patches.send == nil)

assert(send_insert() == nil)
state.alwaysShowSend = true
local disabled_send = send_insert()
assert(disabled_send.label == "SEND_UNAVAILABLE" and disabled_send.action == nil)
assert(disabled_send.children[1].icon == "res://ic_mana_send_message")
empty_without_send = false
assert(send_insert() == nil)
empty_without_send = true
assert(send_insert() ~= nil)
state.alwaysShowSend = false
assert(send_insert() == nil)

assert(relabel() == nil)
state.placeholder = "   "
assert(relabel() == nil)
state.placeholder = "  Write something…  "
assert(relabel() == "Write something…")
state.placeholder = string.rep("é", 128)
assert(relabel() == nil)
