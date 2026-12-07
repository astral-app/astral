#include <cstring>
#include <string>

#include "lauxlib.h"
#include "lua.h"
#include "lualib.h"

namespace {

std::string reply;

const luaL_Reg libraries[] = {
    {LUA_GNAME, luaopen_base},
    {LUA_TABLIBNAME, luaopen_table},
    {LUA_STRLIBNAME, luaopen_string},
    {LUA_MATHLIBNAME, luaopen_math},
    {LUA_UTF8LIBNAME, luaopen_utf8},
    {LUA_COLIBNAME, luaopen_coroutine},
    {"base64", luaopen_base64},
    {"base32", luaopen_base32},
    {"crypto", luaopen_crypto},
    {"url", luaopen_url},
    {"xml", luaopen_xml},
    {"bigint", luaopen_bigint},
    {"buffer", luaopen_buffer},
};

constexpr int instruction_budget = 50000000;

void stop_runaway(lua_State *state, lua_Debug *) {
    luaL_error(state, "stopped after %d instructions; does the plugin loop forever?", instruction_budget);
}

void open_libraries(lua_State *state) {
    for (const luaL_Reg &library : libraries) {
        luaL_requiref(state, library.name, library.func, 1);
        lua_pop(state, 1);
    }
}

std::string error_reply(lua_State *state) {
    const char *message = lua_tostring(state, -1);
    std::string escaped;
    for (const char *character = message ? message : "unknown error"; *character; ++character) {
        switch (*character) {
            case '"': escaped += "\\\""; break;
            case '\\': escaped += "\\\\"; break;
            case '\n': escaped += "\\n"; break;
            default: escaped += *character;
        }
    }
    return "{\"error\":\"" + escaped + "\"}";
}

}

extern "C" const char *playground_run(const char *harness, const char *source) {
    lua_State *state = luaL_newstate();
    if (state == nullptr) {
        reply = "{\"error\":\"out of memory\"}";
        return reply.c_str();
    }
    open_libraries(state);
    lua_sethook(state, stop_runaway, LUA_MASKCOUNT, instruction_budget);
    if (luaL_loadbufferx(state, harness, strlen(harness), "=playground", "t") != LUA_OK) {
        reply = error_reply(state);
    } else {
        lua_pushstring(state, source);
        reply = lua_pcall(state, 1, 1, 0) == LUA_OK ? std::string(lua_tostring(state, -1) ? lua_tostring(state, -1) : "{}") : error_reply(state);
    }
    lua_close(state);
    return reply.c_str();
}
