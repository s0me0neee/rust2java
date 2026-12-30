// `null` when two items can't be ordered.
static <T> Integer lex_cmp(List<T> a, List<T> b, BiFunction<T, T, Integer> cmp) {
    for (int i = 0; i < Math.min(a.size(), b.size()); i++) {
        Integer r = cmp.apply(a.get(i), b.get(i));
        if (r == null || r != 0) {
            return r;
        }
    }
    return Integer.compare(a.size(), b.size());
}
