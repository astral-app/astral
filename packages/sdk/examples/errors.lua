local ok, problem = pcall(astral.storage.set, "", 1)
if not ok and astral.error_kind(problem) == astral.Failure.Limit then
	astral.log("there is no room left")
end

if astral.supports("camera.capture") then
	astral.log("this phone can take photos")
end
