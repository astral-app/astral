#define lparser_c
#define LUA_CORE

#include "../../../../vendor/pluto/src/lprefix.h"
#include "../../../../vendor/pluto/src/lua.h"
#include "../../../../vendor/pluto/src/llex.h"

static const char *spelled_reserved (LexState *ls, int token) {
  if (token == TK_FUNCTION && ls->t.token == TK_FUNCTION && ls->t.seminfo.ts != nullptr)
    return getstr(ls->t.seminfo.ts);
  return luaX_reserved2str(token);
}

#define luaX_reserved2str(token) spelled_reserved(ls, token)
#include "../../../../vendor/pluto/src/lparser.cpp"
#undef luaX_reserved2str
