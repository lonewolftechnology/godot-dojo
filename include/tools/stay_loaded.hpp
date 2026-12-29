#pragma once

/// Keeps this library in memory until the process ends, even after Godot unloads it. The Rust libraries
/// linked into it run their network threads for as long as the process lives, and nothing can stop them:
/// were their code unmapped, whichever ran next while the game quits would crash it.
void stay_loaded();
