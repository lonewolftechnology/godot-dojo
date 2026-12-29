#pragma once

#include <shared_mutex>

/// Keeps the Rust libraries' threads out of Godot once it is shutting down. They run until the process
/// ends (see stay_loaded.hpp), so an update can come at any time, and Godot has nothing left to take it.
class ShutdownGate {
public:
    /// Held while using Godot from such a thread; false if it is too late for that.
    class Pass {
        std::shared_lock<std::shared_mutex> lock;

    public:
        Pass();
        explicit operator bool() const;
    };

    /// Waits for those inside to leave, and lets nobody else in.
    static void close();
};
