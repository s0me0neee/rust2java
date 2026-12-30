// `{:.N}` rounds the exact binary value; Java's `%.2f` makes 1.005 a 1.01.
static String fixed_float(double x, int digits) {
    if (Double.isNaN(x)) {
        return "NaN";
    }
    String sign = x < 0 || 1 / x < 0 ? "-" : "";
    if (Double.isInfinite(x)) {
        return sign + "inf";
    }
    return sign
            + new BigDecimal(Math.abs(x))
                    .setScale(digits, RoundingMode.HALF_EVEN)
                    .toPlainString();
}
