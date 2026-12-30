static double float_rem_euclid(double a, double b) {
    double r = a % b;
    return r < 0 ? r + Math.abs(b) : r;
}

static double float_div_euclid(double a, double b) {
    double q = a / b;
    double whole = q < 0 ? Math.ceil(q) : Math.floor(q);
    if (a % b < 0) {
        return b > 0 ? whole - 1 : whole + 1;
    }
    return whole;
}

static double float_asinh(double x) {
    double a = Math.abs(x);
    double inv = 1 / a;
    return Math.copySign(Math.log1p(a + a / (Math.hypot(1, inv) + inv)), x);
}

static double float_acosh(double x) {
    return x < 1 ? Double.NaN : Math.log(x + Math.sqrt(x - 1) * Math.sqrt(x + 1));
}

static double float_atanh(double x) {
    return 0.5 * Math.log1p(2 * x / (1 - x));
}

static double float_log2(double x) {
    if (!(x > 0) || Double.isInfinite(x)) {
        return Math.log(x);
    }
    // Apart from the exponent, only a small logarithm is left to round.
    int exp = Math.getExponent(x * Math.sqrt(2));
    return exp + Math.log(Math.scalb(x, -exp)) / Math.log(2);
}

static String float_classify(double x, double min_normal) {
    if (Double.isNaN(x)) {
        return "Nan";
    }
    if (Double.isInfinite(x)) {
        return "Infinite";
    }
    return x == 0 ? "Zero" : Math.abs(x) < min_normal ? "Subnormal" : "Normal";
}

static double float_midpoint(double a, double b) {
    double lo = Double.MIN_NORMAL * 2;
    double hi = Double.MAX_VALUE / 2;
    if (Math.abs(a) <= hi && Math.abs(b) <= hi) {
        return (a + b) / 2;
    }
    if (Math.abs(a) < lo) {
        return a + b / 2;
    }
    return Math.abs(b) < lo ? a / 2 + b : a / 2 + b / 2;
}
