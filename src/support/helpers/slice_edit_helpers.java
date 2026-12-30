static <T> void fill_with(List<T> v, Supplier<T> f) {
    v.replaceAll(x -> f.get());
}

static <T> void copy_within(List<T> v, int from, int to, int dest) {
    List<T> part = new ArrayList<>(v.subList(from, to));
    for (int i = 0; i < part.size(); i++) {
        v.set(dest + i, part.get(i));
    }
}

static <T> void swap_with_slice(List<T> a, List<T> b) {
    if (a.size() != b.size()) {
        throw new RuntimeException("destination and source slices have different lengths");
    }
    for (int i = 0; i < a.size(); i++) {
        b.set(i, a.set(i, b.get(i)));
    }
}

// `sep` is one item or a list of them.
@SuppressWarnings("unchecked")
static <T> List<T> slice_join(List<List<T>> v, Object sep) {
    List<T> gap = sep instanceof List<?> l ? (List<T>) l : List.of((T) sep);
    List<T> out = new ArrayList<>();
    for (int i = 0; i < v.size(); i++) {
        if (i > 0) {
            out.addAll(gap);
        }
        out.addAll(v.get(i));
    }
    return out;
}

static <T> Optional<List<T>> slice_strip(List<T> v, List<T> prefix, List<T> suffix) {
    int from = prefix.size();
    int to = v.size() - suffix.size();
    if (from > to
            || !v.subList(0, from).equals(prefix)
            || !v.subList(to, v.size()).equals(suffix)) {
        return Optional.empty();
    }
    return Optional.of(v.subList(from, to));
}
