#define luaX_init pluto_luaX_init
#include "../../../../vendor/pluto/src/llex.cpp"
#undef luaX_init

void luaX_init (lua_State *L) {
  pluto_luaX_init(L);
  TString *fn = luaS_newliteral(L, "fn");
  luaC_fix(L, obj2gco(fn));
  fn->extra = cast_byte(TK_FUNCTION - FIRST_RESERVED + 1);
}
