// Shortest digits without an exponent.
static String display_float(Number x) {
    double v = x.doubleValue();
    if (Double.isNaN(v)) {
        return "NaN";
    }
    if (Double.isInfinite(v)) {
        return v > 0 ? "inf" : "-inf";
    }
    if (v == 0) {
        return 1 / v < 0 ? "-0" : "0";
    }
    return new BigDecimal(x.toString()).stripTrailingZeros().toPlainString();
}
