// Like Display, but with at least `.0`, and an exponent outside 1e-4..1e16.
static String debug_float(Number x) {
    double v = x.doubleValue();
    if (Double.isNaN(v)) {
        return "NaN";
    }
    if (Double.isInfinite(v)) {
        return v > 0 ? "inf" : "-inf";
    }
    if (v == 0) {
        return 1 / v < 0 ? "-0.0" : "0.0";
    }
    BigDecimal d = new BigDecimal(x.toString()).stripTrailingZeros();
    int exp = d.precision() - d.scale() - 1;
    if (exp < -4 || exp >= 16) {
        return d.movePointLeft(exp).toPlainString() + "e" + exp;
    }
    return d.scale() > 0 ? d.toPlainString() : d.toPlainString() + ".0";
}
