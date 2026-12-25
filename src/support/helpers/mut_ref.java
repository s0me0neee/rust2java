// A `&mut` to a value Java can't share: the place it lives in, read and written through lambdas.
record MutRef<T>(Supplier<T> getter, Consumer<T> setter) {
    T get() { return getter.get(); }
    void set(T value) { setter.accept(value); }
}
