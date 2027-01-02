local BELL = "you_bar_notifications_button"
local t = astral.i18n.t
local settings = astral.settings.values

astral.settings.switch("friendRequests", t("FRIEND_REQUESTS"), true, { subtitle = t("FRIEND_REQUESTS_SUBTITLE") })
astral.settings.switch("messageRequests", t("MESSAGE_REQUESTS"), true, { subtitle = t("MESSAGE_REQUESTS_SUBTITLE") })

local friend_requests = astral.live({
	from = astral.LiveSource.Relationships,
	where = |relationship| -> relationship.type == astral.Relationship.Incoming,
	on_change = || -> astral.ui.refresh(),
})
local message_requests = astral.live({
	from = astral.LiveSource.PrivateChannels,
	where = |channel| -> channel.is_message_request == true or channel.is_spam == true,
	on_change = || -> astral.ui.refresh(),
})

local fn hidden_count()
	return (settings.friendRequests and friend_requests:count() or 0) + (settings.messageRequests and message_requests:count() or 0)
end

local fn badge_count(label)
	return tonumber(tostring(label or ""):match("^(%d+)"))
end

local fn shown_count(label)
	local total = badge_count(label)
	return total and total - hidden_count()
end

local fn label_of(id)
	local node = id and astral.ui.node(id)
	return node?.label
end

astral.ui.patch({ within = BELL, type = astral.PatchNodeType.Text }, fn(node)
	local label = label_of(node.node)
	local shown = shown_count(label)
	if not shown or shown == badge_count(label) then
		return nil
	end
	return shown > 0 and { label = { text = tostring(shown) } } or { hidden = true }
end)

astral.settings.on_change("friendRequests", astral.ui.refresh)
astral.settings.on_change("messageRequests", astral.ui.refresh)
