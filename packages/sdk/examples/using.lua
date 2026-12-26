astral.time.after(100, fn()
	local greeter = astral.plugins.use("example-greeter@1.0")
	assert(greeter.greet("Ada") == "Hello, Ada!")

	for _, command in ipairs(astral.commands.list()) do
		astral.log($"/{command.name} comes from {command.plugin}")
	end
	assert(astral.commands.execute("wave") == "👋")
end)
