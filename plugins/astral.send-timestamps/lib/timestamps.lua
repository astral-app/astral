local M = {}

local time = astral.time

M.STYLES = { "R", "t", "T", "d", "D", "f", "F", "s", "S" }

local RELATIVE_UNITS = {
	{ "YEARS", 365 * 24 * 60 * 60 },
	{ "MONTHS", 30 * 24 * 60 * 60 },
	{ "DAYS", 24 * 60 * 60 },
	{ "HOURS", 60 * 60 },
	{ "MINUTES", 60 },
	{ "SECONDS", 1 },
}

fn M.clock_time(text, now)
	local hours, minutes, half = text:match("^%s*(%d%d?):(%d%d) ?([AaPp][Mm])%s*$")
	if not hours then
		hours, minutes = text:match("^%s*(%d%d?):(%d%d)%s*$")
	end
	hours, minutes = tonumber(hours), tonumber(minutes)
	if not hours or minutes > 59 or hours > 24 then
		return nil
	end
	half = half and half:upper()
	if half and (hours < 1 or hours > 12) then
		return nil
	end
	if half == "PM" and hours != 12 then
		hours += 12
	elseif half == "AM" and hours == 12 then
		hours = 0
	end
	local day = time.parts(now)
	local moment = time.from_parts({ year = day.year, month = day.month, day = day.day, hour = hours % 24, minute = minutes })
	return moment < now and time.add(moment, { days = 1 }) or moment
end

fn M.parse(text, now)
	return M.clock_time(text, now) or time.parse(text)
end

fn M.markup(moment, style)
	return string.format("<t:%d:%s>", moment // 1000, style)
end

fn M.replace_times(content, now)
	return (
		content:gsub("`([^`\n]+)`", fn(inner)
			local moment = M.clock_time(inner, now)
			return moment and M.markup(moment, "t") or nil
		end)
	)
end

fn M.relative(seconds)
	local unit, size = "SECONDS", 1
	for _, candidate in ipairs(RELATIVE_UNITS) do
		if math.abs(seconds) >= candidate[2] then
			unit, size = candidate[1], candidate[2]
			break
		end
	end
	local count = math.floor(math.abs(seconds) / size + 0.5)
	return astral.i18n.t(seconds < 0 and $"{unit}_AGO" or $"IN_{unit}", { count = count })
end

local fn clock(moment, twelve_hour, with_seconds)
	local shown = time.parts(moment)
	local hours, minutes = shown.hour, shown.minute
	local seconds = with_seconds and string.format(":%02d", shown.second) or ""
	if not twelve_hour then
		return string.format("%02d:%02d%s", hours, minutes, seconds)
	end
	local half_day_hours = hours % 12 == 0 and 12 or hours % 12
	return string.format("%d:%02d%s %s", half_day_hours, minutes, seconds, hours < 12 and "AM" or "PM")
end

local fn weekday(moment)
	return astral.i18n.t($"WEEKDAY_{time.parts(moment).weekday}")
end

fn M.preview(moment, style, now, locale)
	if style == "R" then
		return M.relative((moment - now) / 1000)
	end
	local american = locale == "en-US"
	if style == "t" or style == "T" then
		return clock(moment, american, style == "T")
	end
	if style == "d" or style == "s" or style == "S" then
		local date = astral.i18n.date(moment, { length = "short" })
		return style == "d" and date or $"{date}, {clock(moment, american, style == "S")}"
	end
	local date = astral.i18n.date(moment, { length = "long", time = style != "D" })
	return style == "F" and astral.i18n.t("WEEKDAY_AND_DATE", { weekday = weekday(moment), date = date }) or date
end

return M
