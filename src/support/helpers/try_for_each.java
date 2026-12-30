static <T, E> Result<Void, E> try_for_each(Stream<T> s, Function<T, Result<Void, E>> f) {
    // `write!` in the closure gives null, not an Ok.
    return s.map(f).filter(r -> r instanceof Err).findFirst().orElse(new Ok<>(null));
}
