// `a + b` on a generic `T`, which holds a boxed number.
@SuppressWarnings("unchecked")
static <T> T arith(T a, char op, T b) {
    Object r =
            switch (a) {
                case Integer x -> (int) long_arith(x, op, (Integer) b);
                case Long x -> long_arith(x, op, (Long) b);
                case Float x -> (float) double_arith(x, op, (Float) b);
                case Double x -> double_arith(x, op, (Double) b);
                default ->
                        throw new UnsupportedOperationException(
                                op + " on " + a.getClass().getSimpleName());
            };
    return (T) r;
}

static long long_arith(long a, char op, long b) {
    return switch (op) {
        case '+' -> a + b;
        case '-' -> a - b;
        case '*' -> a * b;
        case '/' -> a / b;
        default -> a % b;
    };
}

static double double_arith(double a, char op, double b) {
    return switch (op) {
        case '+' -> a + b;
        case '-' -> a - b;
        case '*' -> a * b;
        case '/' -> a / b;
        default -> a % b;
    };
}
