enum class Kind {
    Zero,
    Small,
    Other
};

Kind classify(int n) {
    if (n == 0) {
        return Kind::Zero;
    }
    if (n > 0 && n < 10) {
        return Kind::Small;
    }
    return Kind::Other; // fallback
}
