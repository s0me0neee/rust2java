static <T, B, E> Result<B, E> try_fold_ok(
        Stream<T> s, B init, BiFunction<B, T, Result<B, E>> f) {
    Result<B, E> acc = new Ok<>(init);
    Iterator<T> it = s.iterator();
    while (acc.is_ok() && it.hasNext()) {
        acc = f.apply(acc.unwrap(), it.next());
    }
    return acc;
}
