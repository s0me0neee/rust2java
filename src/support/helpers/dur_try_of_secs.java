static Result<Duration, String> dur_try_of_secs(double s) {
    return s >= 0 && !Double.isInfinite(s)
            ? new Ok<>(dur_of_secs(s))
            : new Err<>("cannot convert float seconds to Duration");
}
