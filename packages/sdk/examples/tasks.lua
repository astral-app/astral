local group = astral.task.group()
group:after(1000, || -> astral.log("a second later"))
group:cancel()

local counting = astral.task.scope(fn()
	for step = 1, 3 do
		astral.log($"step {step}")
		astral.task.yield()
	end
end)
astral.time.after(100, || -> counting:cancel())

astral.time.idle(|| -> astral.log("nothing else is running"))

astral.worker.run(fn(numbers)
	local sum = 0
	for _, number in ipairs(numbers) do
		sum += number
	end
	return sum
end, { 1, 2, 3 }, fn(sum, problem)
	astral.log(problem or $"the sum is {sum}")
end)

local seconds = astral.signal(0)
local stop = seconds:subscribe(|value| -> astral.log($"{value} seconds"))
astral.async(fn()
	astral.await(fn(done)
		astral.time.after(50, done)
	end)
	astral.sleep(50)
	seconds:set(1)
	stop()
end)
