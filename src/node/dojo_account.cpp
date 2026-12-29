#include "node/dojo_account.hpp"

#include <vector>

#include "tools/controller_helper.h"
#include "tools/logger.hpp"

#ifndef __EMSCRIPTEN__
namespace
{
    /// Takes ownership of a string the Rust library allocated.
    String take_string(char* s)
    {
        const String ret = s ? String::utf8(s) : String();
        gd_string_free(s);
        return ret;
    }
}
#endif

bool DojoAccount::create(const String& p_rpc_url, const String& p_private_key, const String& p_address)
{
    close();
#ifdef __EMSCRIPTEN__
    Logger::error("DojoAccount is not available in web builds.");
    return false;
#else
    char* error = nullptr;
    GdAccount* account = gd_account_new(p_rpc_url.utf8().get_data(), p_private_key.utf8().get_data(),
                                        p_address.utf8().get_data(), &error);
    if (!account)
    {
        Logger::error("DojoAccount.create failed:", take_string(error));
        return false;
    }
    internal = std::shared_ptr<GdAccount>(account, gd_account_free);
    address = "0x" + p_address.trim_prefix("0x").to_lower().lpad(64, "0");
    chain_id = take_string(gd_account_chain_id(account));
    return true;
#endif
}

void DojoAccount::close()
{
    internal.reset();
    address = "";
    chain_id = "";
}

String DojoAccount::execute(const TypedArray<Dictionary>& calls) const
{
    // Kept alive for the whole call, even if close() runs on another thread.
    const std::shared_ptr<GdAccount> account = internal;
    if (!account)
    {
        Logger::error("DojoAccount is not initialized.");
        return "";
    }
#ifdef __EMSCRIPTEN__
    return "";
#else
    const auto prepared = ControllerHelper::prepare_calls(calls);
    std::vector<std::vector<const char*>> calldata(prepared.size());
    std::vector<GdCall> c_calls;
    c_calls.reserve(prepared.size());
    for (size_t i = 0; i < prepared.size(); ++i)
    {
        for (const auto& value : prepared[i]->calldata)
        {
            calldata[i].push_back(value.c_str());
        }
        c_calls.push_back({prepared[i]->contract_address.c_str(), prepared[i]->entrypoint.c_str(),
                           calldata[i].data(), calldata[i].size()});
    }

    char* error = nullptr;
    char* hash = gd_account_execute(account.get(), c_calls.data(), c_calls.size(), &error);
    if (!hash)
    {
        const String message = take_string(error);
        Logger::error("DojoAccount.execute failed:", message);
        return message;
    }
    return take_string(hash);
#endif
}

String DojoAccount::execute_single(const String& contract_address, const String& entrypoint,
                                   const Array& calldata) const
{
    Dictionary call;
    call["contract_address"] = contract_address;
    call["entrypoint"] = entrypoint;
    call["calldata"] = calldata;
    return execute(Array::make(call));
}

void DojoAccount::_bind_methods()
{
    ClassDB::bind_method(D_METHOD("create", "rpc_url", "private_key", "address"), &DojoAccount::create);
    ClassDB::bind_method(D_METHOD("is_valid"), &DojoAccount::is_valid);
    ClassDB::bind_method(D_METHOD("close"), &DojoAccount::close);
    ClassDB::bind_method(D_METHOD("get_address"), &DojoAccount::get_address);
    ClassDB::bind_method(D_METHOD("get_chain_id"), &DojoAccount::get_chain_id);
    ClassDB::bind_method(D_METHOD("execute", "calls"), &DojoAccount::execute);
    ClassDB::bind_method(D_METHOD("execute_single", "contract_address", "entrypoint", "calldata"),
                         &DojoAccount::execute_single);
}
