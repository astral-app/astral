local price = astral.i18n.number(1234.5, { fraction = 2 })
local crop = astral.i18n.discord("CROP") or "Crop"
astral.log($"{crop}: {price}")

local today = astral.time.start_of("day")
local yesterday = astral.time.add(today, { days = -1 })
assert(astral.time.days_between(yesterday, today) == 1)

local tokyo = astral.time.zone("Asia/Tokyo")
if tokyo then
	local clock = astral.time.parts(nil, { zone = tokyo.name })
	astral.log(string.format("%02d:%02d %s", clock.hour, clock.minute, tokyo.abbreviation))
end
astral.log($"{#astral.time.zones()} time zones")

local name = astral.text.isolate("דנה")
astral.log($"{name}: 5 messages")
assert(astral.text.length(name) == 5)

for _, run in ipairs(astral.text.markdown("**bold** and `code`")) do
	astral.log($"{run.style}: {run.start}, {run.length}")
end
