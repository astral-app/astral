phone.set("seconds", 2)

local sent = phone.send("hello")
assert(sent:held(), "holds a send")
assert(phone.shows("Sending in 2 s"), "counts from the setting")
phone.wait("the countdown", || -> phone.shows("Sending in 1 s"))
assert(sent:answer() == nil, "still held at the last second")
assert(sent:wait().status == 200 and phone.sent().content == "hello", "sends when the count ends")

local undone = phone.send("oops")
assert(undone:held(), "holds the next send")
phone.press("Undo")
undone:wait()
assert(phone.sent().content == "hello", "an undone send never goes out")
