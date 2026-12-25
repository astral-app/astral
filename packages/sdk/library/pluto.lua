---@meta pluto

---Raises an error with `message` when `value` is nil or false, and returns every argument otherwise.
---@generic T
---@param value? T
---@param message? any
---@param ... any
---@return T value
---@return any ...
function assert(value, message, ...) end

---Compares two versions such as `"1.10.0"` and `"1.9"`, part by part. The result is negative, 0 or positive, like `left - right`.
---@param left string
---@param right string
---@return integer
function compareversions(left, right) end

---Runs `callback` the first time this line is reached, and returns that first result every time.
---@generic T
---@param callback fun(): T
---@return T
function callonce(callback) end

---Describes any value as text for a log, with the contents of tables and the length of texts.
---@param value? any
---@return string
function dumpvar(value) end

---Stops with an error. `level` 1 names the line that called `error`, 2 the line that called that function, and 0 adds no line.
---@param message any
---@param level? integer
function error(message, level) end

---Writes a value as Pluto code that makes it again. Raises an error for functions and for tables that contain themselves.
---@param value any
---@return string
function exportvar(value) end

---Returns the metatable of `value`, or its `__metatable` field when that is set.
---@param value? any
---@return table|nil
function getmetatable(value) end

---Goes through a list in order, from 1 to the first missing item: `for index, item in ipairs(list) do`.
---@generic V
---@param list V[]
---@return function iterator
---@return V[] list
---@return integer start
function ipairs(list) end

---Makes an empty userdata with a metatable of its own.
---@return any
function newuserdata() end

---Returns the key and value after `key`, in no particular order, or nil after the last. Without a key it returns the first pair, so `next(values) == nil` tells whether a table is empty.
---@generic K, V
---@param values table<K, V>
---@param key? K
---@return K|nil key
---@return V|nil value
function next(values, key) end

---Goes through every key and value of a table, in no particular order: `for key, value in pairs(values) do`.
---@generic K, V
---@param values table<K, V>
---@return function iterator
---@return table<K, V> values
---@return nil start
function pairs(values) end

---Calls `callback` and catches its errors. Returns true and the results, or false and the error.
---@param callback fun(...: any): any
---@param ... any
---@return boolean succeeded
---@return any ...
function pcall(callback, ...) end

---Writes its arguments to the log, separated by tabs.
---@param ... any
function print(...) end

---Makes the list of whole numbers from `first` to `last`, or from 1 to `first` when it gets one number.
---@param first integer
---@param last? integer
---@param step? integer
---@return integer[]
function range(first, last, step) end

---Compares two values without calling `__eq`.
---@param left any
---@param right any
---@return boolean
function rawequal(left, right) end

---Reads a field without calling `__index`.
---@param values table
---@param key? any
---@return any
function rawget(values, key) end

---Returns the length of a list or text without calling `__len`.
---@param value table|string
---@return integer
function rawlen(value) end

---Writes a field without calling `__newindex`, and returns the table.
---@generic T
---@param values T
---@param key any
---@param value? any
---@return T
function rawset(values, key, value) end

---Runs another file of the addon once and returns what it returned: `require("lib.text")` runs `lib/text.lua`.
---@param name string
---@return any
function require(name) end

---Returns the arguments from position `first` on, counted from the end when negative. `select("#", ...)` returns how many there are.
---@param first integer|"#"
---@param ... any
---@return any ...
function select(first, ...) end

---Sets or removes the metatable of a table, and returns the table.
---@generic T
---@param values T
---@param metatable table|nil
---@return T
function setmetatable(values, metatable) end

---Reads a number from text such as `"12"`, `"0x1F"` or `"1.5"`, or a whole number in `base` 2 to 36. Returns nil when the text is no number.
---@param value any
---@param base? integer
---@return number|nil
function tonumber(value, base) end

---Turns any value into text, with `__tostring` when its metatable has one.
---@param value any
---@return string
function tostring(value) end

---Returns the name of a value's type: `"nil"`, `"boolean"`, `"number"`, `"string"`, `"table"`, `"function"`, `"thread"` or `"userdata"`.
---@param value any
---@return string
function type(value) end

---Returns the items of a list as separate values, like `table.unpack`.
---@param list table
---@param first? integer
---@param last? integer
---@return any ...
function unpack(list, first, last) end

---Like `tonumber`.
---@param value any
---@param base? integer
---@return number|nil
function utonumber(value, base) end

---Like `tostring`.
---@param value any
---@return string
function utostring(value) end

---Joins its texts into one warning, which `wcall` collects.
---@param message string
---@param ... string
function warn(message, ...) end

---Runs `callback` and returns the warnings it raised with `warn`, one per line.
---@param callback fun()
---@return string
function wcall(callback) end

---Calls `callback` like `pcall`, and passes an error to `handler` first, whose result is returned after false.
---@param callback fun(...: any): any
---@param handler fun(problem: any): any
---@param ... any
---@return boolean succeeded
---@return any ...
function xpcall(callback, handler, ...) end

---Like `math.sdiv`.
---@param left integer
---@param right integer
---@return integer
function sdiv(left, right) end

---Like `math.smod`.
---@param left integer
---@param right integer
---@return integer
function smod(left, right) end

---Like `math.udiv`.
---@param left integer
---@param right integer
---@return integer
function udiv(left, right) end

---Like `math.umod`.
---@param left integer
---@param right integer
---@return integer
function umod(left, right) end

---Work with text. Every function that takes the text first is also a method: `name:strip()` is `string.strip(name)`. Positions count bytes from 1, and negative ones count from the end. Letters outside A to Z take several bytes, and only `utf8` counts them as one.
string = {}

---Returns the bytes from `first` to `last` as numbers, or only the one at `first`.
---@param text string
---@param first? integer
---@param last? integer
---@return integer|nil byte
---@return any ...
function string.byte(text, first, last) end

---Whether two texts are equal when the case of A to Z is ignored.
---@param left string
---@param right string
---@return boolean
function string.casefold(left, right) end

---Makes text from bytes, each 0 to 255. Use `utf8.char` for characters.
---@param ... integer
---@return string
function string.char(...) end

---Whether `part` appears in the text, taken literally.
---@param text string
---@param part string
---@return boolean
function string.contains(text, part) end

---Whether the text ends with `suffix`, taken literally.
---@param text string
---@param suffix string
---@return boolean
function string.endswith(text, suffix) end

---Returns where `pattern` first matches at or after `from`, then its captures. With `plain` the pattern is taken literally.
---@param text string
---@param pattern string
---@param from? integer
---@param plain? boolean
---@return integer|nil first
---@return integer|nil last
---@return any ...
function string.find(text, pattern, from, plain) end

---Fills in a template: `%d` whole number, `%.2f` number with two decimals, `%s` any value, `%5s` padded to 5, `%x` hexadecimal, `%q` quoted and `%%` a percent sign.
---@param template string
---@param ... any
---@return string
function string.format(template, ...) end

---Groups the digits of a whole number: `string.formatint(1234567)` is `"1,234,567"`.
---@param number integer|string
---@param separator? string
---@param group? integer
---@return string
function string.formatint(number, separator, group) end

---Reads bytes from hexadecimal digits, the reverse of `tohex`. Other characters are skipped.
---@param digits string
---@return string
function string.fromhex(digits) end

---Goes through every match of `pattern`: `for word in text:gmatch("%w+") do`. Gives the captures, or the whole match without any.
---@param text string
---@param pattern string
---@param from? integer
---@return fun(): string
function string.gmatch(text, pattern, from) end

---Replaces the matches of `pattern`, at most `limit`, and returns the new text and how many it replaced. In a text `%1` is the first capture; a table is looked up and a function is called with the first capture.
---@param text string
---@param pattern string
---@param replacement string|number|table|fun(...: string): any
---@param limit? integer
---@return string text
---@return integer replaced
function string.gsub(text, pattern, replacement, limit) end

---Whether the text only has letters A to Z and digits. True for an empty text.
---@param text string
---@return boolean
function string.isalnum(text) end

---Whether the text only has letters A to Z. True for an empty text.
---@param text string
---@return boolean
function string.isalpha(text) end

---Whether the text only has ASCII characters. True for an empty text.
---@param text string
---@return boolean
function string.isascii(text) end

---Whether the text only has lowercase letters a to z. True for an empty text.
---@param text string
---@return boolean
function string.islower(text) end

---Whether the text only has uppercase letters A to Z. True for an empty text.
---@param text string
---@return boolean
function string.isupper(text) end

---Whether the text only has spaces, tabs and line breaks. True for an empty text.
---@param text string
---@return boolean
function string.iswhitespace(text) end

---Returns how many bytes the text has, like `#text`. `utf8.len` counts characters.
---@param text string
---@return integer
function string.len(text) end

---Returns how many letters have to be added, removed or changed to turn one text into the other.
---@param left string
---@param right string
---@return integer
function string.levenshtein(left, right) end

---Makes the letters A to Z lowercase.
---@param text string
---@return string
function string.lower(text) end

---Removes spaces and line breaks from the start, or every character that is in `characters`.
---@param text string
---@param characters? string
---@return string
function string.lstrip(text, characters) end

---Returns the captures of the first match of `pattern`, or the whole match without any, or nil.
---@param text string
---@param pattern string
---@param from? integer
---@return string|nil match
---@return any ...
function string.match(text, pattern, from) end

---Packs values into bytes as `format` describes: `string.pack("<I4", 7)` is 7 in four bytes, lowest first.
---@param format string
---@param ... any
---@return string
function string.pack(format, ...) end

---Returns how many bytes `string.pack` writes for a format without texts of varying length.
---@param format string
---@return integer
function string.packsize(format) end

---Cuts the text at the first `separator`, or the last one with `from_end`, and returns what is before and after it. Both are nil without a separator.
---@param text string
---@param separator string
---@param from_end? boolean
---@return string|nil before
---@return string|nil after
function string.partition(text, separator, from_end) end

---Repeats the text `count` times, with `separator` between.
---@param text string
---@param count integer
---@param separator? string
---@return string
function string.rep(text, count, separator) end

---Replaces `original`, taken literally, at most `limit` times.
---@param text string
---@param original string
---@param replacement string
---@param limit? integer
---@return string
function string.replace(text, original, replacement, limit) end

---Returns the bytes in reverse order.
---@param text string
---@return string
function string.reverse(text) end

---Returns where `pattern` matches last, searching backwards from `from`. With `plain` the pattern is taken literally.
---@param text string
---@param pattern string
---@param from? integer
---@param plain? boolean
---@return integer|nil first
---@return integer|nil last
function string.rfind(text, pattern, from, plain) end

---Removes spaces and line breaks from the end, or every character that is in `characters`.
---@param text string
---@param characters? string
---@return string
function string.rstrip(text, characters) end

---Returns `length` bytes of the text from `first` on, or the rest without a length.
---@param text string
---@param first integer
---@param length? integer
---@return string
function string.span(text, first, length) end

---Cuts the text at every `separator`, into at most `limit` parts. An empty separator gives every byte.
---@param text string
---@param separator string
---@param limit? integer
---@return string[]
function string.split(text, separator, limit) end

---Whether the text starts with `prefix`, taken literally.
---@param text string
---@param prefix string
---@return boolean
function string.startswith(text, prefix) end

---Removes spaces and line breaks from both ends, or every character that is in `characters`.
---@param text string
---@param characters? string
---@return string
function string.strip(text, characters) end

---Returns the bytes from `first` to `last`, both included. The end is the last byte without `last`.
---@param text string
---@param first? integer
---@param last? integer
---@return string
function string.sub(text, first, last) end

---Writes every byte as two hexadecimal digits.
---@param text string
---@param is_spaced? boolean
---@param is_uppercase? boolean
---@return string
function string.tohex(text, is_spaced, is_uppercase) end

---Shortens the text to `length` bytes. With `has_dots` the last three of them become `...`.
---@param text string
---@param length integer
---@param has_dots? boolean
---@return string
function string.truncate(text, length, has_dots) end

---Like `string.format`.
---@param template string
---@param ... any
---@return string
function string.uformat(template, ...) end

---Reads the values that `string.pack` wrote with the same format, then the position after them.
---@param format string
---@param text string
---@param from? integer
---@return any ...
function string.unpack(format, text, from) end

---Makes the letters a to z uppercase.
---@param text string
---@return string
function string.upper(text) end

---Work with lists and other tables. Functions named like a deed (`filter`, `map`, `reverse`) change the table they get and return it. Those named like a result (`filtered`, `mapped`, `reversed`) leave it alone and return a new one.
table = {}

---Returns the last item of a list.
---@generic V
---@param list V[]
---@return V|nil
function table.back(list) end

---Whether `callback` returns something true for every value.
---@generic V
---@param values table<any, V>
---@param callback fun(value: V): any
---@return any
function table.checkall(values, callback) end

---Cuts the values into lists of `size` items; the last one may have fewer.
---@generic V
---@param values table<any, V>
---@param size integer
---@return V[][]
function table.chunk(values, size) end

---Removes everything from a table.
---@param values table
function table.clear(values) end

---Copies a table and the tables inside it. A `depth` of 1 copies only the outer one.
---@generic T
---@param values T
---@param depth? integer
---@return T
function table.clone(values, depth) end

---Joins the texts and numbers of a list, with `separator` between.
---@param list table
---@param separator? string
---@param first? integer
---@param last? integer
---@return string
function table.concat(list, separator, first, last) end

---Returns the key under which `value` is in the table, or nil.
---@generic K, V
---@param values table<K, V>
---@param value? V
---@return K|nil
function table.contains(values, value) end

---Counts how often each value is in the table, as a table from value to count.
---@generic V
---@param values table<any, V>
---@return table<V, integer>
function table.countvalues(values) end

---Makes an empty table with room for `items` list items and `fields` named fields.
---@param items integer
---@param fields? integer
---@return table
function table.create(items, fields) end

---Removes repeated values from the table itself. The rest keep their keys, which leaves gaps in a list; `deduped` leaves none.
---@generic T
---@param values T
---@return T
function table.dedup(values) end

---Makes a list of the values without repeats.
---@generic V
---@param values table<any, V>
---@return V[]
function table.deduped(values) end

---Like `table.dedup`.
---@generic T
---@param values T
---@return T
function table.deduplicate(values) end

---Like `table.deduped`.
---@generic V
---@param values table<any, V>
---@return V[]
function table.deduplicated(values) end

---Removes the values for which `callback` returns nil or false from the table itself. The rest keep their keys, which leaves gaps in a list; `reorder` closes them. With `has_keys` the callback gets the key and the value.
---@generic T
---@param values T
---@param callback fun(value: any, other?: any): any
---@param has_keys? boolean
---@return T
function table.filter(values, callback, has_keys) end

---Like `table.filter` on a copy.
---@generic T
---@param values T
---@param callback fun(value: any, other?: any): any
---@param has_keys? boolean
---@return T
function table.filtered(values, callback, has_keys) end

---Returns the first value for which `callback` returns something true.
---@generic V
---@param values table<any, V>
---@param callback fun(value: V): any
---@return V|nil
function table.find(values, callback) end

---Returns the key of the first value for which `callback` returns something true.
---@generic K, V
---@param values table<K, V>
---@param callback fun(value: V): any
---@return K|nil
function table.findindex(values, callback) end

---Like `table.findindex`.
---@generic K, V
---@param values table<K, V>
---@param callback fun(value: V): any
---@return K|nil
function table.findkey(values, callback) end

---Calls `callback` for every value until it returns something, and returns that. With `has_keys` the callback gets the key and the value.
---@param values table
---@param callback fun(value: any, other?: any): any
---@param has_keys? boolean
---@return any
function table.foreach(values, callback, has_keys) end

---Returns the length of a list, like `#list`.
---@param list table
---@return integer
function table.getn(list) end

---Adds an item to the end of a list: `table.insert(list, item)`. With three arguments the second is the position, and later items move up.
---@param list table
---@param position any
---@param value? any
function table.insert(list, position, value) end

---Swaps keys and values.
---@generic K, V
---@param values table<K, V>
---@return table<V, K>
function table.invert(values) end

---Whether the table is a list without gaps. True for an empty table.
---@param values table
---@return boolean
function table.isarray(values) end

---Makes a list of the keys, in no particular order.
---@generic K
---@param values table<K, any>
---@return K[]
function table.keys(values) end

---Replaces every value of the table itself with what `callback` returns for it. With `has_keys` the callback gets the key and the value.
---@param values table
---@param callback fun(value: any, other?: any): any
---@param has_keys? boolean
---@return table
function table.map(values, callback, has_keys) end

---Like `table.map` on a copy.
---@param values table
---@param callback fun(value: any, other?: any): any
---@param has_keys? boolean
---@return table
function table.mapped(values, callback, has_keys) end

---Returns the greatest number in a table.
---@param values table<any, number>
---@return number
function table.max(values) end

---Returns the smallest number in a table.
---@param values table<any, number>
---@return number
function table.min(values) end

---Reads an item of a list with a position that starts over after the end.
---@generic V
---@param list V[]
---@param index integer
---@return V|nil
function table.modget(list, index) end

---Writes an item of a list with a position that starts over after the end.
---@param list table
---@param index integer
---@param value? any
function table.modset(list, index, value) end

---Copies the items `first` to `last` of a list to position `target` on, in the same list or in `destination`, which it returns.
---@param list table
---@param first integer
---@param last integer
---@param target integer
---@param destination? table
---@return table
function table.move(list, first, last, target, destination) end

---Makes a list of its arguments, with their number in the field `n`.
---@param ... any
---@return table
function table.pack(...) end

---Combines all values into one: `callback` gets the total so far, which begins with `start` or 0, and the next value.
---@param values table
---@param callback fun(total: any, value: any): any
---@param start? any
---@return any
function table.reduce(values, callback, start) end

---Removes and returns the item at `position`, or the last one, and moves later items down.
---@generic V
---@param list V[]
---@param position? integer
---@return V|nil
function table.remove(list, position) end

---Closes the gaps between the numbered items of the table itself.
---@generic T
---@param values T
---@return T
function table.reorder(values) end

---Makes a list of the numbered items without gaps.
---@generic V
---@param values V[]
---@return V[]
function table.reordered(values) end

---Reverses the order of the list itself.
---@generic T
---@param list T
---@return T
function table.reverse(list) end

---Makes a list with the items in reverse order.
---@generic V
---@param list V[]
---@return V[]
function table.reversed(list) end

---Counts all fields of a table, also those that aren't numbered. With `skips_items` it leaves out the list items.
---@param values table
---@param skips_items? boolean
---@return integer
function table.size(values, skips_items) end

---Makes a list of the items from `first` to `last`, both included. Negative positions count from the end.
---@generic V
---@param list V[]
---@param first integer
---@param last? integer
---@return V[]
function table.slice(list, first, last) end

---Sorts the list itself. `is_before` tells whether its first argument comes before the second; without it smaller values come first.
---@generic V
---@param list V[]
---@param is_before? fun(left: V, right: V): boolean
---@return V[]
function table.sort(list, is_before) end

---Like `table.sort` on a copy.
---@generic V
---@param list V[]
---@param is_before? fun(left: V, right: V): boolean
---@return V[]
function table.sorted(list, is_before) end

---Returns the items of a list as separate values.
---@generic V
---@param list V[]
---@param first? integer
---@param last? integer
---@return V|nil ...
function table.unpack(list, first, last) end

---Makes a list of the values, in no particular order.
---@generic V
---@param values table<any, V>
---@return V[]
function table.values(values) end

---Work with numbers. Angles are in radians.
math = {}

---Infinity, greater than every other number.
---@type number
math.huge = 1e9999

---Infinity, like `math.huge`.
---@type number
math.inf = 1e9999

---The greatest whole number.
---@type integer
math.maxinteger = 9223372036854775807

---The smallest whole number.
---@type integer
math.mininteger = -9223372036854775808

---The number π.
---@type number
math.pi = 3.141592653589793

---Returns a number without its sign.
---@param number number
---@return number
function math.abs(number) end

---Returns the angle with this cosine.
---@param number number
---@return number
function math.acos(number) end

---Returns the angle with this sine.
---@param number number
---@return number
function math.asin(number) end

---Returns the angle of the point `x`, `y`, or the one with the tangent `y` without an `x`.
---@param y number
---@param x? number
---@return number
function math.atan(y, x) end

---Like `math.atan`.
---@param y number
---@param x? number
---@return number
function math.atan2(y, x) end

---Returns the cube root.
---@param number number
---@return number
function math.cbrt(number) end

---Rounds up to a whole number.
---@param number number
---@return integer
function math.ceil(number) end

---Counts the zero bits before the first one bit.
---@param number integer
---@return integer
function math.clz(number) end

---Returns the cosine of an angle.
---@param angle number
---@return number
function math.cos(angle) end

---Counts the zero bits after the last one bit.
---@param number integer
---@return integer
function math.ctz(number) end

---Turns radians into degrees.
---@param angle number
---@return number
function math.deg(angle) end

---Returns e to the power of `number`.
---@param number number
---@return number
function math.exp(number) end

---Rounds down to a whole number.
---@param number number
---@return integer
function math.floor(number) end

---Returns what is left of a division, with the sign of `left`. `%` takes the sign of the right side.
---@param left number
---@param right number
---@return number
function math.fmod(left, right) end

---Splits a number into a fraction from 0.5 to 1 and a power of 2.
---@param number number
---@return number fraction
---@return integer exponent
function math.frexp(number) end

---Returns the length of the longest side of a right triangle.
---@param x number
---@param y number
---@return number
function math.hypot(x, y) end

---Whether a value is the result of a calculation without an answer, such as `0/0`.
---@param value? any
---@return boolean
function math.isnan(value) end

---Returns `fraction` times 2 to the power of `exponent`.
---@param fraction number
---@param exponent integer
---@return number
function math.ldexp(fraction, exponent) end

---Returns the logarithm to `base`, or the natural one.
---@param number number
---@param base? number
---@return number
function math.log(number, base) end

---Returns the greatest of its arguments.
---@param first number
---@param ... number
---@return number
function math.max(first, ...) end

---Returns the smallest of its arguments.
---@param first number
---@param ... number
---@return number
function math.min(first, ...) end

---Splits a number into its whole part and the rest.
---@param number number
---@return number whole
---@return number fraction
function math.modf(number) end

---Counts the one bits.
---@param number integer
---@return integer
function math.popcnt(number) end

---Turns degrees into radians.
---@param angle number
---@return number
function math.rad(angle) end

---Like `math.random`.
---@param first? integer
---@param last? integer
---@return number
function math.rand(first, last) end

---Returns a random number from 0 up to 1, a whole one from 1 to `first`, or one from `first` to `last`. Use `astral.crypto.random_bytes` for secrets.
---@param first? integer
---@param last? integer
---@return number
function math.random(first, last) end

---Makes `math.random` give the same numbers again after the same seed.
---@param seed? integer
---@param extra? integer
---@return integer seed
---@return integer extra
function math.randomseed(seed, extra) end

---Rounds to the nearest whole number, and halves away from zero.
---@param number number
---@return integer
function math.round(number) end

---Divides whole numbers and rounds toward zero. Dividing by 0 gives 0.
---@param left integer
---@param right integer
---@return integer
function math.sdiv(left, right) end

---Returns the sine of an angle.
---@param angle number
---@return number
function math.sin(angle) end

---Returns what is left of `math.sdiv`, with the sign of `left`. Dividing by 0 gives `left`.
---@param left integer
---@param right integer
---@return integer
function math.smod(left, right) end

---Returns the square root.
---@param number number
---@return number
function math.sqrt(number) end

---Returns the tangent of an angle.
---@param angle number
---@return number
function math.tan(angle) end

---Turns `3.0` or `"3"` into the whole number 3. Returns nil for a value that isn't whole.
---@param value? any
---@return integer|nil
function math.tointeger(value) end

---Drops the decimals.
---@param number number
---@return integer
function math.trunc(number) end

---Returns `"integer"`, `"float"`, or nil for a value that is no number.
---@param value any
---@return string|nil
function math.type(value) end

---Divides whole numbers taken as unsigned. Dividing by 0 gives 0.
---@param left integer
---@param right integer
---@return integer
function math.udiv(left, right) end

---Whether `left` is less than `right`, both taken as unsigned.
---@param left integer
---@param right integer
---@return boolean
function math.ult(left, right) end

---Returns what is left of `math.udiv`. Dividing by 0 gives `left`.
---@param left integer
---@param right integer
---@return integer
function math.umod(left, right) end

---Work with text as characters instead of bytes.
utf8 = {}

---A pattern that matches one character: `for letter in text:gmatch(utf8.charpattern) do`.
---@type string
utf8.charpattern = "[\0-\x7F\xC2-\xFD][\x80-\xBF]*"

---Makes text from the numbers of characters: `utf8.char(0x1F600)` is an emoji.
---@param ... integer
---@return string
function utf8.char(...) end

---Returns the numbers of the characters that start between the bytes `first` and `last`, or only the one at `first`. `is_lax` also takes numbers that aren't valid characters.
---@param text string
---@param first? integer
---@param last? integer
---@param is_lax? boolean
---@return integer code
---@return any ...
function utf8.codepoint(text, first, last, is_lax) end

---Goes through the characters: `for position, code in utf8.codes(text) do`. Raises an error for text that isn't valid.
---@param text string
---@param is_lax? boolean
---@return function iterator
---@return string text
---@return integer start
function utf8.codes(text, is_lax) end

---Turns UTF-16 bytes into text, the reverse of `to16`.
---@param bytes string
---@return string
function utf8.from16(bytes) end

---Counts the characters that start between the bytes `first` and `last`. For text that isn't valid it returns nil and the position of the first wrong byte.
---@param text string
---@param first? integer
---@param last? integer
---@param is_lax? boolean
---@return integer|nil length
---@return integer|nil wrong_byte
function utf8.len(text, first, last, is_lax) end

---Returns the first and last byte of the character number `count`, counted from byte `from` on. A negative count goes backwards, and 0 finds the character that byte `from` is part of.
---@param text string
---@param count integer
---@param from? integer
---@return integer|nil first
---@return integer|nil last
function utf8.offset(text, count, from) end

---Turns text into UTF-16 bytes.
---@param text string
---@return string
function utf8.to16(text) end

---Functions that can pause and go on later. Calls such as `astral.time.after` are simpler for waiting.
coroutine = {}

---Ends a paused coroutine and closes its variables. Returns true, or false and the error it had stopped with.
---@param routine thread
---@return boolean succeeded
---@return any problem
function coroutine.close(routine) end

---Makes a coroutine that runs `callback` once it is resumed.
---@param callback fun(...: any): any
---@return thread
function coroutine.create(callback) end

---Whether the running function, or `routine`, can pause.
---@param routine? thread
---@return boolean
function coroutine.isyieldable(routine) end

---Starts a coroutine, or goes on where it paused; `yield` returns the further arguments there. Returns true and what it yields or returns, or false and its error.
---@param routine thread
---@param ... any
---@return boolean succeeded
---@return any ...
function coroutine.resume(routine, ...) end

---Returns the running coroutine, and whether it is the main one.
---@return thread routine
---@return boolean is_main
function coroutine.running() end

---Returns `"suspended"`, `"running"`, `"normal"` for one that resumed another, or `"dead"`.
---@param routine thread
---@return string
function coroutine.status(routine) end

---Makes a function that resumes a coroutine each time it is called. Its errors are raised.
---@param callback fun(...: any): any
---@return fun(...: any): any
function coroutine.wrap(callback) end

---Like `coroutine.resume`, but raises errors and returns only the results.
---@param routine thread
---@param ... any
---@return any ...
function coroutine.xresume(routine, ...) end

---Pauses the running coroutine. `resume` returns the arguments, and its own next arguments are what `yield` returns.
---@param ... any
---@return any ...
function coroutine.yield(...) end
