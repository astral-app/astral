local M = {}

local MINUTE_MS = 60 * 1000
local DAY_MS = 24 * 60 * MINUTE_MS

M.STYLES = { "R", "t", "T", "d", "D", "f", "F", "s", "S" }

local VALID_STYLE = { R = true, t = true, T = true, d = true, D = true, f = true, F = true, s = true, S = true }

local MONTHS = {
	"January",
	"February",
	"March",
	"April",
	"May",
	"June",
	"July",
	"August",
	"September",
	"October",
	"November",
	"December",
}

local WEEKDAYS = { "Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday" }

local RELATIVE_UNITS = {
	{ "year", 365 * 24 * 60 * 60 },
	{ "month", 30 * 24 * 60 * 60 },
	{ "day", 24 * 60 * 60 },
	{ "hour", 60 * 60 },
	{ "minute", 60 },
	{ "second", 1 },
}

local fn days_from_civil(year, month, day)
	local shifted = month <= 2 and year - 1 or year
	local era = (shifted >= 0 and shifted or shifted - 399) // 400
	local year_of_era = shifted - era * 400
	local day_of_year = (153 * (month + (month > 2 and -3 or 9)) + 2) // 5 + day - 1
	local day_of_era = year_of_era * 365 + year_of_era // 4 - year_of_era // 100 + day_of_year
	return era * 146097 + day_of_era - 719468
end

local fn civil_from_days(days)
	local shifted = days + 719468
	local era = (shifted >= 0 and shifted or shifted - 146096) // 146097
	local day_of_era = shifted - era * 146097
	local year_of_era = (day_of_era - day_of_era // 1460 + day_of_era // 36524 - day_of_era // 146096) // 365
	local day_of_year = day_of_era - (365 * year_of_era + year_of_era // 4 - year_of_era // 100)
	local month_index = (5 * day_of_year + 2) // 153
	local day = day_of_year - (153 * month_index + 2) // 5 + 1
	local month = month_index < 10 and month_index + 3 or month_index - 9
	local year = year_of_era + era * 400 + (month <= 2 and 1 or 0)
	return year, month, day
end

local fn iso_minutes(text)
	local year, month, day, hours, minutes = text:match("^(%d+)%-(%d+)%-(%d+) (%d+):(%d+)")
	if not year then
		return nil
	end
	local days = days_from_civil(tonumber(year), tonumber(month), tonumber(day))
	return days * 24 * 60 + tonumber(hours) * 60 + tonumber(minutes)
end

fn M.offset_ms(now)
	local universal = iso_minutes(astral.time.iso(now))
	local local_time = iso_minutes(astral.time.iso(now, { local_time = true }))
	if not universal or not local_time then
		return 0
	end
	return (local_time - universal) * MINUTE_MS
end

local fn moment_at(local_ms)
	local before, after = M.offset_ms(local_ms - DAY_MS), M.offset_ms(local_ms + DAY_MS)
	local first, second = local_ms - before, local_ms - after
	if M.offset_ms(first) != before and M.offset_ms(second) == after then
		return second
	end
	return first
end

local fn local_moment(year, month, day, hours, minutes, seconds)
	local days = days_from_civil(year, month, day)
	return moment_at(days * DAY_MS + ((hours * 60 + minutes) * 60 + seconds) * 1000)
end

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
	local local_now = now + M.offset_ms(now)
	local midnight = local_now - local_now % DAY_MS
	local today = midnight + (hours * 60 + minutes) * MINUTE_MS
	local moment = moment_at(today)
	return moment < now and moment_at(today + DAY_MS) or moment
end

local fn date_time(text)
	local year, month, day, rest = text:match("^%s*(%d%d%d%d)%-(%d%d?)%-(%d%d?)(.*)$")
	if not year then
		return nil
	end
	year, month, day = tonumber(year), tonumber(month), tonumber(day)
	if month < 1 or month > 12 or day < 1 or day > 31 then
		return nil
	end
	if rest:match("^%s*$") then
		return local_moment(year, month, day, 0, 0, 0)
	end
	local hours, minutes, seconds = rest:match("^[T ](%d%d?):(%d%d):?(%d?%d?)%s*$")
	hours, minutes = tonumber(hours), tonumber(minutes)
	if not hours or hours > 23 or minutes > 59 then
		return nil
	end
	return local_moment(year, month, day, hours, minutes, tonumber(seconds) or 0)
end

fn M.parse(text, now)
	return M.clock_time(text, now) or date_time(text)
end

fn M.is_style(style)
	return VALID_STYLE[style] == true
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
	local unit, size = "second", 1
	for _, candidate in ipairs(RELATIVE_UNITS) do
		if math.abs(seconds) >= candidate[2] then
			unit, size = candidate[1], candidate[2]
			break
		end
	end
	local count = math.floor(math.abs(seconds) / size + 0.5)
	local units = $"{count} {unit}{count == 1 and "" or "s"}"
	return seconds < 0 and $"{units} ago" or $"in {units}"
end

local fn parts(moment, offset)
	local local_ms = moment + offset
	local days = local_ms // DAY_MS
	local within = local_ms % DAY_MS // 1000
	local year, month, day = civil_from_days(days)
	return {
		year = year,
		month = month,
		day = day,
		hours = within // 3600,
		minutes = within % 3600 // 60,
		seconds = within % 60,
		weekday = WEEKDAYS[days % 7 + 1],
	}
end

local fn clock(at, twelve_hour, with_seconds)
	local seconds = with_seconds and string.format(":%02d", at.seconds) or ""
	if not twelve_hour then
		return string.format("%02d:%02d%s", at.hours, at.minutes, seconds)
	end
	local hours = at.hours % 12 == 0 and 12 or at.hours % 12
	return string.format("%d:%02d%s %s", hours, at.minutes, seconds, at.hours < 12 and "AM" or "PM")
end

local fn short_date(at, american)
	local first, second = at.day, at.month
	if american then
		first, second = at.month, at.day
	end
	return string.format("%02d/%02d/%d", first, second, at.year)
end

fn M.preview(moment, style, now, locale)
	if style == "R" then
		return M.relative((moment - now) / 1000)
	end
	local at = parts(moment, M.offset_ms(moment))
	local american = locale == "en-US"
	local long_date = american and $"{MONTHS[at.month]} {at.day}, {at.year}" or $"{at.day} {MONTHS[at.month]} {at.year}"
	if style == "t" or style == "T" then
		return clock(at, american, style == "T")
	elseif style == "d" then
		return short_date(at, american)
	elseif style == "s" or style == "S" then
		return $"{short_date(at, american)}, {clock(at, american, style == "S")}"
	elseif style == "D" then
		return long_date
	elseif style == "f" then
		return $"{long_date} {clock(at, american)}"
	end
	return $"{at.weekday}, {long_date} {clock(at, american)}"
end

return M
