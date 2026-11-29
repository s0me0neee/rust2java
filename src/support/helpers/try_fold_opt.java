static <T, B> Optional<B> try_fold_some(Stream<T> s, B init, BiFunction<B, T, Optional<B>> f) {
B acc = init;
for (Iterator<T> it = s.iterator(); it.hasNext();) { Optional<B> r = f.apply(acc, it.next()); if (r.isEmpty()) return r; acc = r.get(); }
return Optional.of(acc); }
