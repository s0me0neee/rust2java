// `{:e}`: the shortest digits, or `digits` of them after the point.
static String sci_float(Number x, int digits) {
    double v = x.doubleValue();
    if (Double.isNaN(v)) {
        return "NaN";
    }
    String sign = v < 0 || 1 / v < 0 ? "-" : "";
    if (Double.isInfinite(v)) {
        return sign + "inf";
    }
    BigDecimal d =
            digits < 0
                    ? new BigDecimal(x.toString()).stripTrailingZeros()
                    : new BigDecimal(v)
                            .round(new MathContext(digits + 1, RoundingMode.HALF_EVEN));
    int exp = v == 0 ? 0 : d.precision() - d.scale() - 1;
    BigDecimal m = d.abs().movePointLeft(exp);
    return sign + (digits < 0 ? m : m.setScale(digits)).toPlainString() + "e" + exp;
}
