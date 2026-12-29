#pragma once
#include <memory>

#include "godot_cpp/classes/node.hpp"
#include "godot_cpp/core/class_db.hpp"
#include "godot_cpp/variant/dictionary.hpp"
#include "godot_cpp/variant/string.hpp"
#include "godot_cpp/variant/typed_array.hpp"

#include "tools/account_ffi.h"

using namespace godot;

/// A plain Starknet account (address and private key), for local chains, bots and tests.
class DojoAccount : public Node {
    GDCLASS(DojoAccount, Node)

    std::shared_ptr<GdAccount> internal;
    String address;
    String chain_id;

public:
    DojoAccount() = default;
    ~DojoAccount() override = default;

    bool create(const String &p_rpc_url, const String &p_private_key, const String &p_address);
    bool is_valid() const { return internal != nullptr; }
    void close();

    String get_address() const { return address; }
    String get_chain_id() const { return chain_id; }

    String execute(const TypedArray<Dictionary> &calls) const;
    String execute_single(const String &contract_address, const String &entrypoint, const Array &calldata) const;

protected:
    static void _bind_methods();
};
