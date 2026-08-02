struct Point {
    double x;
    double y;

    double length() const {
        return x * x + y * y;
    }
};
