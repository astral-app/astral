astral.plugins.expose("example-greeter@1.0", {
	greet = |name| -> $"Hello, {name}!",
})

astral.commands.register({
	name = "wave",
	description = "Waves at someone",
	execute = || -> "👋",
})
