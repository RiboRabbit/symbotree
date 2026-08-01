#include <iostream>

#define LOG(msg) std::cout << msg << std::endl

#if defined(DEBUG)
#define VERBOSE 1
#else
#define VERBOSE 0
#endif

int main() {
    LOG("symbotree cpp-macros fixture");
    return VERBOSE;
}
