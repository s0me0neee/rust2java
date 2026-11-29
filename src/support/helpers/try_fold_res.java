static <T, B, E> Result<B, E> try_fold_ok(Stream<T> s, B init, BiFunction<B, T, Result<B, E>> f) {
B acc = init;
for (Iterator<T> it = s.iterator(); it.hasNext();) { Result<B, E> r = f.apply(acc, it.next()); if (r instanceof Err) return r; acc = r.unwrap(); }
return new Ok<>(acc); }
