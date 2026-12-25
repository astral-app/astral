local t = astral.i18n.t

astral.settings.switch("overRoleIcons", t("OVER_ROLE_ICONS"), false, { subtitle = t("OVER_ROLE_ICONS_SUBTITLE") })

local DAY_MS = 24 * 60 * 60 * 1000
local WINDOW_MS = 7 * DAY_MS
local DISCORD_EPOCH = 1420070400000
local DID_REJOIN = 1


local fn guild_created_at(guild_id)
	return (math.tointeger(guild_id) >> 22) + DISCORD_EPOCH
end

local fn is_new_member(guild_id, member, now)
	local joined = member and astral.time.parse(member.joined_at or "")
	if not joined or joined > now or now - joined > WINDOW_MS then
		return false
	end
	if ((member.flags or 0) & DID_REJOIN) != 0 then
		return false
	end
	return now - guild_created_at(guild_id) >= WINDOW_MS
end

local fn has_role_icon(node, member)
	local guild = node:guild()
	for _, role_id in ipairs(member?.roles or {}) do
		local role = guild and guild.roles[role_id]
		if role and type(role.icon) == "string" and role.icon != "" then
			return true
		end
	end
	return false
end

astral.ui.decorate(astral.Target.MessageAuthor, fn(node)
	if not node.user_id or not node.guild_id or node:is_bot() then
		return nil
	end
	local member = node:member()
	if not is_new_member(node.guild_id, member, astral.time.now_ms()) then
		return nil
	end
	if has_role_icon(node, member) and not astral.settings.values.overRoleIcons then
		return nil
	end
	return astral.Pill(t("NEW_HERE"), { icon = "sprout.png" }):on_press("sprout")
end, fn()
	astral.ui.tooltip(t("NEW_HERE"))
end)
