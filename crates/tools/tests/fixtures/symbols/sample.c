static int square(int value) {
    return value * value;
}

__attribute__((noinline)) int sum_squares(int count) {
    int total = 0;
    for (int index = 0; index < count; index++) {
        total += square(index);
    }
    return total;
}

__attribute__((noinline)) int answer(void) {
    return sum_squares(4) + 28;
}
