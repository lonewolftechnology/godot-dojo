#include "tools/shutdown_gate.hpp"

#include <mutex>

namespace {
    // Never destroyed: the threads outlive this library's static objects.
    std::shared_mutex &mutex() {
        static auto *m = new std::shared_mutex;
        return *m;
    }
    bool closed = false;
}

ShutdownGate::Pass::Pass() : lock(mutex()) {}

ShutdownGate::Pass::operator bool() const { return !closed; }

void ShutdownGate::close() {
    const std::unique_lock<std::shared_mutex> lock(mutex());
    closed = true;
}
