local room
room = astral.room.join("chess", fn(event)
	if event.event == "open" then
		astral.room.send(room, "e4")
		astral.log($"{#astral.room.members(room)} players")
	elseif event.event == "message" and event.data == "resign" then
		astral.room.leave(room)
	end
end)
