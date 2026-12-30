static final BigInteger U128_MASK = BigInteger.ONE.shiftLeft(128).subtract(BigInteger.ONE);
static final BigInteger I128_MAX = BigInteger.ONE.shiftLeft(127).subtract(BigInteger.ONE);
static final BigInteger I128_MIN = BigInteger.ONE.shiftLeft(127).negate();

// Rust's release-mode overflow: keep the low 128 bits.
static BigInteger u128(BigInteger v) {
    return fits128(v, false) ? v : v.and(U128_MASK);
}

static BigInteger i128(BigInteger v) {
    if (fits128(v, true)) {
        return v;
    }
    BigInteger u = v.and(U128_MASK);
    return u.testBit(127) ? u.subtract(BigInteger.ONE.shiftLeft(128)) : u;
}

static boolean fits128(BigInteger v, boolean signed) {
    return signed ? v.bitLength() <= 127 : v.signum() >= 0 && v.bitLength() <= 128;
}

static Optional<BigInteger> checked128(BigInteger v, boolean signed) {
    return fits128(v, signed) ? Optional.of(v) : Optional.empty();
}

static BigInteger saturate128(BigInteger v, boolean signed) {
    return signed ? v.max(I128_MIN).min(I128_MAX) : v.max(BigInteger.ZERO).min(U128_MASK);
}

// `f as i128`: truncates toward zero, saturates, and NaN is 0.
static BigInteger big_of(double d, boolean signed) {
    if (Double.isNaN(d)) {
        return BigInteger.ZERO;
    }
    if (Double.isInfinite(d)) {
        return saturate128(d > 0 ? U128_MASK : I128_MIN, signed);
    }
    return saturate128(new BigDecimal(d).toBigInteger(), signed);
}

static Map.Entry<BigInteger, Boolean> overflowing128(BigInteger v, boolean signed) {
    return Map.entry(signed ? i128(v) : u128(v), !fits128(v, signed));
}

// The 16 two's complement bytes; `to_ne_bytes` is little-endian, like the targets Rust runs on.
static List<Integer> bytes128(BigInteger v, boolean be) {
    List<Integer> out = new ArrayList<>();
    for (int i = 0; i < 16; i++) {
        out.add(v.shiftRight(8 * (be ? 15 - i : i)).intValue() & 0xFF);
    }
    return out;
}

static BigInteger from_bytes128(List<Integer> b, boolean be, boolean signed) {
    BigInteger v = BigInteger.ZERO;
    for (int i = 0; i < 16; i++) {
        v = v.shiftLeft(8).or(BigInteger.valueOf(b.get(be ? i : 15 - i)));
    }
    return signed ? i128(v) : v;
}

static BigInteger reverse_bits128(BigInteger v, boolean signed) {
    BigInteger r = BigInteger.ZERO;
    for (int i = 0; i < 128; i++) {
        if (v.testBit(i)) {
            r = r.setBit(127 - i);
        }
    }
    return signed ? i128(r) : r;
}
