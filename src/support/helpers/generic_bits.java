@SuppressWarnings("unchecked")
static <T> T bits(T a, char op, T b) {
    Object r =
            switch (a) {
                case Integer x -> (int) long_bits(x, op, (Integer) b);
                case Long x -> long_bits(x, op, (Long) b);
                case Boolean x -> long_bits(x ? 1 : 0, op, (Boolean) b ? 1 : 0) == 1;
                default ->
                        throw new UnsupportedOperationException(
                                op + " on " + a.getClass().getSimpleName());
            };
    return (T) r;
}

static long long_bits(long a, char op, long b) {
    return switch (op) {
        case '&' -> a & b;
        case '|' -> a | b;
        default -> a ^ b;
    };
}
