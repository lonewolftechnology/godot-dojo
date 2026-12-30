#pragma once
#include <memory>

#include "godot_cpp/classes/node.hpp"
#include "godot_cpp/core/class_db.hpp"
#include "godot_cpp/variant/dictionary.hpp"
#include "godot_cpp/variant/string.hpp"
#include "godot_cpp/variant/typed_array.hpp"

#include "tools/account_ffi.h"

using namespace godot;

/// A plain Starknet account, signing with a private key the game holds.
class DojoAccount : public Node {
    GDCLASS(DojoAccount, Node)

    std::shared_ptr<GdAccount> internal;
    String address;
    String chain_id;
    int64_t gas_limit = 0;

    bool set_account(GdAccount *p_account, char *p_error, const char *p_method);

public:
    DojoAccount() = default;
    ~DojoAccount() override = default;

    bool create(const String &p_rpc_url, const String &p_private_key, const String &p_address);
    bool open(const String &p_rpc_url, const String &p_private_key, const String &p_class_hash);
    bool is_valid() const { return internal != nullptr; }
    void close();

    void set_gas_limit(int64_t p_limit) { gas_limit = p_limit > 0 ? p_limit : 0; }
    int64_t get_gas_limit() const { return gas_limit; }

    String get_address() const { return address; }
    String get_chain_id() const { return chain_id; }

    String execute(const TypedArray<Dictionary> &calls) const;
    String execute_single(const String &contract_address, const String &entrypoint, const Array &calldata) const;

protected:
    static void _bind_methods();
};
