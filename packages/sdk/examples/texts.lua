local price = astral.i18n.number(1234.5, { fraction = 2 })
local crop = astral.i18n.discord("CROP") or "Crop"
astral.log($"{crop}: {price}")

local today = astral.time.start_of("day")
local yesterday = astral.time.add(today, { days = -1 })
assert(astral.time.days_between(yesterday, today) == 1)
