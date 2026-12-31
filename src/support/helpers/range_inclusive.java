// `a..=b` kept as a value.
record RangeInclusive<T>(T start, T end) {
    public String toString() {
        return start + "..=" + end;
    }
}
