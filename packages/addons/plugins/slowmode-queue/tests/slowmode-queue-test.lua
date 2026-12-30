local HOLD_LIMIT_MS = 600 * 1000
local ANSWER_MS = 50
local PATH = "/api/v9/channels/7/messages"

local now = 1000000
local rate = 0
local timers = {}
local held = {}
local sent = {}
local refused = {}
local shown = {}
local hook

local fn after(ms, callback)
	timers[#timers + 1] = { at = now + ms, callback = callback }
end

local fn deliver(request)
	sent[#sent + 1] = { id = request.id, at = now }
	after(ANSWER_MS, || -> hook.response(request, { status = 200, headers = {}, body = "{}" }))
end

local decide

local fn expire(request, token)
	if held[request.id] == token then
		held[request.id] = nil
		decide(request, hook.expired and hook.expired(request, "timeout"))
	end
end

fn decide(request, answer)
	if answer == "hold" then
		local token = { request = request }
		held[request.id] = token
		after(HOLD_LIMIT_MS, || -> expire(request, token))
	elseif type(answer) == "table" and answer.status then
		refused[#refused + 1] = { id = request.id, status = answer.status }
	else
		deliver(request)
	end
end

local fn send(id)
	local request = { id = id, method = "POST", path = PATH, headers = {}, body = "" }
	decide(request, hook.request(request))
end

local fn run_until(moment)
	while true do
		local next_index
		for index, timer in ipairs(timers) do
			if timer.at <= moment and (not next_index or timer.at < timers[next_index].at) then
				next_index = index
			end
		end
		if not next_index then
			break
		end
		local timer = table.remove(timers, next_index)
		now = timer.at
		timer.callback()
	end
	now = moment
end

astral = {
	Permission = { ADMINISTRATOR = 8, BYPASS_SLOWMODE = 1 << 52 },
	i18n = {
		t = fn(key, values) return key .. ":" .. tostring(values?.seconds or values?.time or "") end,
		date = fn(milliseconds) return tostring(milliseconds) end,
	},
	time = { now_ms = || -> now, after = after },
	json = { encode = || -> "{}", decode = || -> {} },
	permissions = { any = || -> false },
	discord = {
		stored = || -> { rate_limit_per_user = rate },
		me = || -> "1",
		permissions = || -> 0,
		channel_guild = || -> "9",
	},
	toasts = {
		show = fn(options)
			shown[#shown + 1] = options
			return { update = || -> nil, close = || -> nil }
		end,
	},
	net = {
		HOLD = "hold",
		intercept = fn(spec) hook = spec end,
		release = fn(id)
			local waiting = held[id]
			if waiting then
				held[id] = nil
				deliver(waiting.request)
			end
		end,
		respond = fn(id, response)
			local waiting = held[id]
			if waiting then
				held[id] = nil
				decide(waiting.request, response)
			end
		end,
	},
}
dofile(arg[1])

rate = 900
local start = now
send("a")
send("b")
assert(#sent == 1 and #refused == 1 and refused[1].status == 429, "a wait beyond ten minutes is not taken")
assert(shown[1].content == "TOO_LONG:" .. tostring(start + 900 * 1000), "it says when slowmode ends")
run_until(start + 700 * 1000)
assert(#sent == 1, "nothing leaves early")
run_until(start + 901 * 1000)
send("c")
assert(#sent == 2 and sent[2].id == "c", "the channel is free once slowmode ended")

run_until(now + 901 * 1000)
sent, refused = {}, {}
rate = 120
for id = 1, 8 do
	send(tostring(id))
end
run_until(now + 8 * 121 * 1000)
assert(#sent == 8 and #refused == 0, "every queued message leaves")
for index = 2, #sent do
	assert(sent[index].id == tostring(index), "in the order they were sent")
	assert(sent[index].at - sent[index - 1].at >= rate * 1000, "one per cooldown")
end

run_until(now + 121 * 1000)
sent = {}
send("first")
send("second")
rate = 3600
run_until(now + 601 * 1000)
assert(#sent == 1 and refused[1].id == "second", "a slowmode that grew hands the message back")
rate = 0
send("free")
assert(#sent == 2, "and leaves the channel free")

print("slowmode queue ok")
