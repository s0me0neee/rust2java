static <T> Integer lex_cmp(List<T> a, List<T> b, BiFunction<T, T, Integer> c) {
int n = Math.min(a.size(), b.size());
for (int i = 0; i < n; i++) { Integer r = c.apply(a.get(i), b.get(i)); if (r == null || r != 0) return r; }
return Integer.compare(a.size(), b.size()); }
