// `a..b` kept as a value.
record Range<T>(T start, T end) {
    public String toString() {
        return start + ".." + end;
    }
}
