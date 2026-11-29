static double float_rem_euclid(double a, double b) { double r = a % b; return r < 0 ? r + Math.abs(b) : r; }
static double float_div_euclid(double a, double b) {
double q = a / b; q = q < 0 ? Math.ceil(q) : Math.floor(q); if (a % b < 0) return b > 0 ? q - 1 : q + 1; return q; }
static double float_asinh(double x) { double a = Math.abs(x), i = 1 / a; return Math.copySign(Math.log1p(a + a / (Math.hypot(1, i) + i)), x); }
static double float_acosh(double x) { return x < 1 ? Double.NaN : Math.log(x + Math.sqrt(x - 1) * Math.sqrt(x + 1)); }
static double float_atanh(double x) { return 0.5 * Math.log1p(2 * x / (1 - x)); }
static double float_log2(double x) {
if (x > 0 && x < Double.POSITIVE_INFINITY && (Double.doubleToRawLongBits(x) & 0xFFFFFFFFFFFFFL) == 0 && x >= Double.MIN_NORMAL) return Math.getExponent(x);
return Math.log(x) / Math.log(2); }
static String float_classify(double x, double minNormal) {
return Double.isNaN(x) ? "Nan" : Double.isInfinite(x) ? "Infinite" : x == 0 ? "Zero" : Math.abs(x) < minNormal ? "Subnormal" : "Normal"; }
static double float_midpoint(double a, double b) {
double lo = Double.MIN_NORMAL * 2, hi = Double.MAX_VALUE / 2;
if (Math.abs(a) <= hi && Math.abs(b) <= hi) return (a + b) / 2;
if (Math.abs(a) < lo) return a + b / 2; if (Math.abs(b) < lo) return a / 2 + b; return a / 2 + b / 2; }
