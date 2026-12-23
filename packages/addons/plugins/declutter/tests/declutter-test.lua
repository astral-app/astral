local strings = {}
local patches, gateway, intercepts = {}, nil, {}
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
			return { switch = fn() end }
		end,
	},
	ui = {
		patch = fn(selector, func)
			if selector.string then
				strings[selector.string] = selector.label or selector.text_suffix
			end
			patches[selector.id or ($"label:{selector.label}")] = func
		end,
	},
	events = {
		on = fn(_, func)
			gateway = func
		end,
	},
	net = {
		intercept = fn(definition)
			intercepts[#intercepts + 1] = definition
		end,
	},
	json = {
		decode = |text| -> load($"return {text}")(),
		encode = |value| -> value,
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
assert(gateway({ type = astral.DispatchType.MessageCreate, data = { author = { id = "1", avatar_decoration_data = {} } } }) == nil)
values.avatarDecorations = true
values.serverTags = true
local stripped = gateway({
	type = astral.DispatchType.MessageCreate,
	data = { author = { id = "1", avatar_decoration_data = {}, primary_guild = {} } },
})
assert(stripped and stripped.author.avatar_decoration_data == nil and stripped.author.primary_guild == nil)
local response = intercepts[1].response({}, { status = 200, body = "{{author = {avatar_decoration_data = {}}}}" })
assert(response and response.body[1].author.avatar_decoration_data == nil)
values.profileFrames = true
local profile = intercepts[2].response({}, {
	status = 200,
	body = "{user = {collectibles = {}}, user_profile = {collectibles = {{type = 1}}}}",
})
assert(profile and profile.body.user_profile.collectibles == nil and profile.body.user.collectibles != nil)
print("declutter ok")
