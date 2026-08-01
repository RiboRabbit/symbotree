// ENGINE-401 structural-intent fixture: insecure call sites for surgery routing.
char* copy_user(char* dst, const char* src) {
    strcpy(dst, src);
    return dst;
}

void* allocate_buffer(size_t n) {
    return malloc(n);
}

int risk_check(int ok) {
    if (!ok) {
        return -1;
    }
    return 0;
}

int main() {
    char buf[64];
    copy_user(buf, "payload");
    void* p = allocate_buffer(64);
    return risk_check(p != 0);
}
