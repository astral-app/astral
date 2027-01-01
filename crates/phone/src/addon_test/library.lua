local enums, chunk, debug = ...
local PATIENCE = 15
local SETTLE = 0.3
local SOON = 2

local function line_of_test()
	local level = 2
	while true do
		local info = debug.getinfo(level, "Sl")
		if not info then
			return nil
		end
		if info.source == chunk then
			return info.currentline
		end
		level = level + 1
	end
end

local bench = setmetatable({}, {
	__index = function(_, act)
		return function(...)
			local done, answer = coroutine.yield(act, line_of_test(), { ... })
			if not done then
				error(answer, 3)
			end
			return answer
		end
	end,
})

os = { clock = bench.clock, time = bench.time }

astral = load("return " .. enums, "=enums")()
phone = {}

local rules = {}

local function rule_about(name, holds, patience)
	assert(type(name) == "string" and type(holds) == "function", "a rule has a name and a check")
	rules[#rules + 1] = { name = name, holds = holds, patience = patience, line = line_of_test() }
end

function phone.always(name, holds)
	rule_about(name, holds, 0)
end

function phone.soon(name, holds, seconds)
	rule_about(name, holds, seconds or SOON)
end

local function check_rules()
	local late = false
	for _, rule in ipairs(rules) do
		local worked, holds = pcall(rule.holds)
		if worked and holds then
			rule.since = nil
		else
			rule.since = rule.since or os.clock()
			if os.clock() - rule.since >= rule.patience then
				local why = worked and "" or ", " .. tostring(holds)
				error(chunk:sub(2) .. ":" .. rule.line .. ": broke the rule " .. rule.name .. why, 0)
			end
			late = true
		end
	end
	return late
end

local function forget_rules()
	for _, rule in ipairs(rules) do
		rule.since = nil
	end
	return #rules
end

local function tick()
	bench.tick()
	check_rules()
end

function phone.settle()
	local done = os.clock() + SETTLE
	repeat
		tick()
	until os.clock() > done
end

function phone.wait(what, done)
	local deadline = os.clock() + PATIENCE
	while true do
		local value = done()
		if value then
			return value
		end
		if os.clock() > deadline then
			error(what .. " never came", 2)
		end
		tick()
	end
end

local Exchange = {}
Exchange.__index = Exchange

function Exchange:answer()
	return bench.answer(self.id)
end

function Exchange:held()
	phone.settle()
	return self:answer() == nil
end

function Exchange:wait()
	return phone.wait("the answer to " .. self.route, function()
		return self:answer()
	end)
end

function phone.request(method, route, body)
	return setmetatable({ id = bench.request(method, route, body), route = route }, Exchange)
end

function phone.channel()
	return bench.facts().channel
end

function phone.channels()
	return bench.facts().channels
end

function phone.me()
	return bench.facts().me
end

function phone.friend()
	for _, person in ipairs(bench.facts().people) do
		if person.id ~= phone.me() and not person.bot then
			return person.id
		end
	end
end

local nonces = 0

function phone.nonce()
	nonces = nonces + 1
	return tostring(((os.time() * 1000 - 1420070400000) << 22) + nonces)
end

function phone.send(content, fields)
	local body = { content = content, nonce = phone.nonce(), tts = false, flags = 0 }
	for key, value in pairs(fields or {}) do
		body[key] = value
	end
	return phone.request("POST", "/channels/" .. phone.channel() .. "/messages", body)
end

function phone.messages()
	return bench.messages("server", phone.channel())
end

function phone.sent()
	local messages = phone.messages()
	return messages[#messages]
end

function phone.received(id)
	for _, message in ipairs(bench.messages("client", phone.channel())) do
		if message.id == id then
			return message
		end
	end
end

function phone.hears(content, fields)
	local command = { kind = "message", user = phone.friend(), content = content }
	for key, value in pairs(fields or {}) do
		command[key] = value
	end
	local message = bench.act(command)
	tick()
	return message
end

function phone.view_as(roles)
	bench.view_as(roles)
	tick()
end

function phone.change_channel(fields)
	bench.change_channel(phone.channel(), fields)
	tick()
end

function phone.network(mode)
	bench.network(mode)
	tick()
end

function phone.act(command)
	local done = bench.act(command)
	tick()
	return done
end

function phone.gateway(kind, data)
	bench.gateway(kind, data)
	tick()
end

function phone.web(url, answer)
	bench.web(url, answer or {})
	tick()
end

function phone.restart(start)
	bench.restart(start)
	phone.settle()
end

function phone.set(key, value)
	bench.set(key, value)
	tick()
end

function phone.press(label)
	phone.wait("a control named " .. label, function()
		return bench.press(label)
	end)
	tick()
end

function phone.catch_up()
	bench.fall_behind()
	phone.settle()
	return bench.catch_up()
end

phone.shows = bench.shows
phone.count = bench.count
phone.eval = bench.eval

return pcall, check_rules, forget_rules
