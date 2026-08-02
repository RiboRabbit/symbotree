#include <cstdio>

class File {
public:
    explicit File(const char* path) : handle_(std::fopen(path, "r")) {}
    ~File() {
        if (handle_) {
            std::fclose(handle_); // close on scope exit
        }
    }

private:
    std::FILE* handle_;
};
