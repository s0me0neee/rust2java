static BigInteger int_val(long v, int bits, boolean signed) {
    BigInteger b = BigInteger.valueOf(v);
    return signed ? b : b.and(int_max(bits, false));
}

static BigInteger int_min(int bits, boolean signed) {
    return signed ? BigInteger.ONE.shiftLeft(bits - 1).negate() : BigInteger.ZERO;
}

static BigInteger int_max(int bits, boolean signed) {
    return BigInteger.ONE.shiftLeft(signed ? bits - 1 : bits).subtract(BigInteger.ONE);
}

static boolean int_fits(BigInteger r, int bits, boolean signed) {
    return r.compareTo(int_min(bits, signed)) >= 0 && r.compareTo(int_max(bits, signed)) <= 0;
}

static long int_wrap(BigInteger r, int bits, boolean signed) {
    BigInteger m = r.and(int_max(bits, false));
    return (signed && m.testBit(bits - 1) ? m.subtract(BigInteger.ONE.shiftLeft(bits)) : m)
            .longValue();
}

static long int_sat(BigInteger r, int bits, boolean signed) {
    return r.max(int_min(bits, signed)).min(int_max(bits, signed)).longValue();
}

static long int_strict(BigInteger r, int bits, boolean signed) {
    if (!int_fits(r, bits, signed)) {
        throw new RuntimeException("arithmetic operation overflowed");
    }
    return r.longValue();
}

static <T> T int_panic(String m) {
    throw new RuntimeException(m);
}

static BigInteger int_div_euclid(BigInteger x, BigInteger y) {
    BigInteger q = x.divide(y);
    return x.remainder(y).signum() < 0 ? q.subtract(BigInteger.valueOf(y.signum())) : q;
}

static int int_ilog(BigInteger v, long base) {
    if (v.signum() <= 0) {
        throw new RuntimeException("argument of integer logarithm must be positive");
    }
    BigInteger b = BigInteger.valueOf(base);
    int n = 0;
    for (BigInteger left = v; left.compareTo(b) >= 0; left = left.divide(b)) {
        n++;
    }
    return n;
}

static BigInteger int_isqrt(BigInteger v) {
    if (v.signum() < 0) {
        throw new RuntimeException("argument of integer square root cannot be negative");
    }
    return v.sqrt();
}

static BigInteger int_next_multiple(BigInteger x, BigInteger y) {
    BigInteger r = x.mod(y);
    return r.signum() == 0 ? x : x.add(y.subtract(r));
}

static BigInteger int_next_pow2(BigInteger x) {
    return x.signum() <= 0
            ? BigInteger.ONE
            : BigInteger.ONE.shiftLeft(x.subtract(BigInteger.ONE).bitLength());
}
