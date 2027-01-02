local t = astral.i18n.t
local Pill, Shape = astral.Pill, astral.Shape

local MINUTE_MS = 60000
local MINUTES_PER_HOUR, MINUTES_PER_DAY = 60, 1440
local SECONDS_PER_DAY = 86400

local fn days_from_civil(year, month, day)
	year = month <= 2 and year - 1 or year
	local era = (year >= 0 and year or year - 399) // 400
	local year_of_era = year - era * 400
	local day_of_year = (153 * (month + (month > 2 and -3 or 9)) + 2) // 5 + day - 1
	local day_of_era = year_of_era * 365 + year_of_era // 4 - year_of_era // 100 + day_of_year
	return era * 146097 + day_of_era - 719468
end

local fn parse_iso_ms(text)
	if type(text) != "string" then
		return nil
	end
	local year, month, day, hour, minute, second, rest =
		text:match("^(%d%d%d%d)%-(%d%d)%-(%d%d)T(%d%d):(%d%d):(%d%d)(.*)$")
	if not year then
		return nil
	end
	local fraction = rest:match("^%.(%d+)") or "0"
	local sign, offset_hours, offset_minutes = rest:match("([%+%-])(%d%d):(%d%d)$")
	local offset = sign and (tonumber(offset_hours) * 60 + tonumber(offset_minutes)) * (sign == "+" and 1 or -1) or 0
	local seconds = days_from_civil(tonumber(year), tonumber(month), tonumber(day)) * SECONDS_PER_DAY
		+ tonumber(hour) * 3600
		+ tonumber(minute) * 60
		+ tonumber(second)
		- offset * 60
	return seconds * 1000 + tonumber(fraction:sub(1, 3) .. string.rep("0", 3 - math.min(#fraction, 3)))
end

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
	local deadline = member and parse_iso_ms(member.communication_disabled_until)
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
