static String dur_debug(Duration d) {
long s = d.getSeconds(); int n = d.getNano(); long whole, frac; int digits; String unit;
if (s > 0) { whole = s; frac = n; digits = 9; unit = "s"; }
else if (n >= 1_000_000) { whole = n / 1_000_000; frac = n % 1_000_000; digits = 6; unit = "ms"; }
else if (n >= 1_000) { whole = n / 1_000; frac = n % 1_000; digits = 3; unit = "µs"; }
else return n + "ns";
String f = frac == 0 ? "" : ("." + String.format("%0" + digits + "d", frac)).replaceAll("0+$", "");
return whole + f + unit; }
static double dur_secs(Duration d) { return d.getSeconds() + d.getNano() / 1e9; }
static Duration dur_of_secs(double s) {
if (!(s >= 0) || Double.isInfinite(s)) throw new RuntimeException("cannot convert float seconds to Duration");
long secs = (long) s; return Duration.ofSeconds(secs, Math.round((s - secs) * 1e9)); }
static Optional<Duration> dur_checked_sub(Duration a, Duration b) { return a.compareTo(b) >= 0 ? Optional.of(a.minus(b)) : Optional.empty(); }
static Optional<Duration> dur_checked_div(Duration a, long n) { return n == 0 ? Optional.empty() : Optional.of(a.dividedBy(n)); }
static Duration dur_saturating_sub(Duration a, Duration b) { return a.compareTo(b) >= 0 ? a.minus(b) : Duration.ZERO; }
