local price = astral.i18n.number(1234.5, { fraction = 2 })
local crop = astral.i18n.discord("CROP") or "Crop"
astral.log($"{crop}: {price}")

local today = astral.time.start_of("day")
local yesterday = astral.time.add(today, { days = -1 })
assert(astral.time.days_between(yesterday, today) == 1)

local name = astral.text.isolate("דנה")
astral.log($"{name}: 5 messages")
assert(astral.text.length(name) == 5)

for _, run in ipairs(astral.text.markdown("**bold** and `code`")) do
	astral.log($"{run.style}: {run.start}, {run.length}")
end
