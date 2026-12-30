static BigInteger big_arith(BigInteger a, char op, BigInteger b) {
    return switch (op) {
        case '+' -> a.add(b);
        case '-' -> a.subtract(b);
        case '*' -> a.multiply(b);
        case '/' -> a.divide(b);
        case '%' -> a.remainder(b);
        case '&' -> a.and(b);
        case '|' -> a.or(b);
        default -> a.xor(b);
    };
}
