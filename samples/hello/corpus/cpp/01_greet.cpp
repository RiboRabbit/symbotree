#include <iostream>
#include <string>

// Greeting helper.
std::string greet(const std::string& name) {
    return "hello, " + name;
}

int main() {
    std::cout << greet("symbotree") << std::endl;
    return 0;
}
