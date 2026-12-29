#pragma once
// C functions of godot-dojo-core/src/account.rs. Not in web builds (see lib.rs).
#include <cstddef>

struct GdAccount;

struct GdCall
{
    const char* contract_address;
    const char* entrypoint;
    const char* const* calldata;
    size_t calldata_len;
};

extern "C" {
GdAccount* gd_account_new(const char* rpc_url, const char* private_key, const char* address, char** error);
char* gd_account_chain_id(const GdAccount* account);
char* gd_account_execute(const GdAccount* account, const GdCall* calls, size_t calls_len, char** error);
void gd_account_free(GdAccount* account);
void gd_string_free(char* s);
}
