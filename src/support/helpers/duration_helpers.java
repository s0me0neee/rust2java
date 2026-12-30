static String dur_debug(Duration d) {
    BigDecimal nanos =
            BigDecimal.valueOf(d.getSeconds())
                    .movePointRight(9)
                    .add(BigDecimal.valueOf(d.getNano()));
    if (d.getSeconds() > 0) {
        return dur_text(nanos, 9) + "s";
    }
    if (d.getNano() >= 1_000_000) {
        return dur_text(nanos, 6) + "ms";
    }
    return d.getNano() >= 1_000 ? dur_text(nanos, 3) + "µs" : d.getNano() + "ns";
}

static String dur_text(BigDecimal nanos, int digits) {
    return nanos.movePointLeft(digits).stripTrailingZeros().toPlainString();
}

static double dur_secs(Duration d) {
    return d.getSeconds() + d.getNano() / 1e9;
}

static Duration dur_of_secs(double s) {
    if (!(s >= 0) || Double.isInfinite(s)) {
        throw new RuntimeException("cannot convert float seconds to Duration");
    }
    BigDecimal exact = new BigDecimal(s).setScale(9, RoundingMode.HALF_EVEN);
    BigDecimal[] parts = exact.divideAndRemainder(BigDecimal.ONE);
    return Duration.ofSeconds(parts[0].longValue(), parts[1].movePointRight(9).longValue());
}

static Optional<Duration> dur_checked_sub(Duration a, Duration b) {
    return a.compareTo(b) >= 0 ? Optional.of(a.minus(b)) : Optional.empty();
}

static Optional<Duration> dur_checked_div(Duration a, long n) {
    return n == 0 ? Optional.empty() : Optional.of(a.dividedBy(n));
}

static Duration dur_saturating_sub(Duration a, Duration b) {
    return a.compareTo(b) >= 0 ? a.minus(b) : Duration.ZERO;
}
