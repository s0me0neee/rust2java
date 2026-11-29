static <T, E> Result<Void, E> try_for_each(Stream<T> s, Function<T, Result<Void, E>> f) {
for (Iterator<T> it = s.iterator(); it.hasNext();) { Result<Void, E> r = f.apply(it.next()); if (r instanceof Err) return r; }
return new Ok<>(null); }
