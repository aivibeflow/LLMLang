#include <cerrno>
#include <cstddef>
#include <string_view>
#include <unistd.h>

static size_t byte_length(std::string_view bytes) {
#ifdef MIGRATED
    return bytes.size();
#else
    size_t length = 0;
    for ([[maybe_unused]] char byte : bytes) ++length;
    return length;
#endif
}

int main() {
    std::string_view message = "Hello, world!\n";
    while (byte_length(message) != 0) {
        const ssize_t count = write(STDOUT_FILENO, message.data(), byte_length(message));
        if (count < 0 && errno == EINTR) continue;
        if (count <= 0) return 1;
        message.remove_prefix(static_cast<size_t>(count));
    }
    return 0;
}
