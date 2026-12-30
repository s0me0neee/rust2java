static <T, B> Optional<B> try_fold_some(Stream<T> s, B init, BiFunction<B, T, Optional<B>> f) {
    Optional<B> acc = Optional.of(init);
    Iterator<T> it = s.iterator();
    while (acc.isPresent() && it.hasNext()) {
        acc = f.apply(acc.get(), it.next());
    }
    return acc;
}
