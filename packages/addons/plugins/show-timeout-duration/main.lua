local t = astral.i18n.t
local Pill, Shape = astral.Pill, astral.Shape

local MINUTE_MS = 60000
local MINUTES_PER_HOUR, MINUTES_PER_DAY = 60, 1440


local fn format_remaining(left)
	local total = math.max(1, math.ceil(left / MINUTE_MS))
	local days = total // MINUTES_PER_DAY
	local hours = (total % MINUTES_PER_DAY) // MINUTES_PER_HOUR
	local minutes = total % MINUTES_PER_HOUR
	if days > 0 then
		return hours > 0 and string.format("%dd %dh", days, hours) or string.format("%dd", days)
	end
	if hours > 0 then
		return minutes > 0 and string.format("%dh %dm", hours, minutes) or string.format("%dh", hours)
	end
	return string.format("%dm", minutes)
end

local waiting = {}

local fn refresh_at_next_minute(user_id, left)
	if waiting[user_id] then
		return
	end
	waiting[user_id] = true
	astral.time.after((left - 1) % MINUTE_MS + 1, fn()
		waiting[user_id] = nil
		astral.ui.refresh({ user = user_id })
	end)
end

local fn time_left(node)
	local member = node.user_id and node:member()
	local deadline = member and astral.time.parse(member.communication_disabled_until or "")
	local left = deadline and deadline - astral.time.now_ms() or 0
	return left > 0 and left or nil
end

astral.ui.decorate(astral.Target.MessageAuthor, fn(node)
	local left = time_left(node)
	if not left then
		return nil
	end
	refresh_at_next_minute(node.user_id, left)
	return Pill("• " .. t("TIMEOUT_REMAINING", { remaining = format_remaining(left) })):shaped(Shape.Text):on_press("timeout")
end, fn(node)
	local left = time_left(node)
	if left then
		astral.ui.tooltip(t("TIMEOUT_EXPIRES_IN", { remaining = format_remaining(left) }))
	end
end)
