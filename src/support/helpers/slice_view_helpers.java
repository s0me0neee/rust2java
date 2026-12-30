// At most `n` parts; a negative `n` is no limit.
static <T> List<List<T>> slice_split(List<T> v, Predicate<T> p, int n, boolean inclusive) {
    List<List<T>> out = new ArrayList<>();
    if (n == 0) {
        return out;
    }
    int start = 0;
    for (int i = 0; i < v.size() && out.size() != n - 1; i++) {
        if (p.test(v.get(i))) {
            out.add(v.subList(start, inclusive ? i + 1 : i));
            start = i + 1;
        }
    }
    if (!inclusive || start < v.size()) {
        out.add(v.subList(start, v.size()));
    }
    return out;
}

static <T> List<List<T>> slice_rsplit(List<T> v, Predicate<T> p, int n) {
    List<List<T>> out = new ArrayList<>();
    if (n == 0) {
        return out;
    }
    int end = v.size();
    for (int i = v.size() - 1; i >= 0 && out.size() != n - 1; i--) {
        if (p.test(v.get(i))) {
            out.add(v.subList(i + 1, end));
            end = i;
        }
    }
    out.add(v.subList(0, end));
    return out;
}

static <T> List<List<T>> rchunks(List<T> v, int k, boolean exact) {
    List<List<T>> out = new ArrayList<>();
    for (int end = v.size(); end >= (exact ? k : 1); end -= k) {
        out.add(v.subList(Math.max(0, end - k), end));
    }
    return out;
}

static <T> List<List<T>> chunks_of(List<T> v, int from, int k) {
    List<List<T>> out = new ArrayList<>();
    for (int i = from; i + k <= v.size(); i += k) {
        out.add(v.subList(i, i + k));
    }
    return out;
}

static <T> List<List<T>> chunk_by(List<T> v, BiPredicate<T, T> same) {
    List<List<T>> out = new ArrayList<>();
    int start = 0;
    for (int i = 1; i <= v.size(); i++) {
        if (i == v.size() || !same.test(v.get(i - 1), v.get(i))) {
            out.add(v.subList(start, i));
            start = i;
        }
    }
    return out;
}

// The rows as one list; writes go through to them.
static <T> List<T> flat_view(List<List<T>> v) {
    int k = v.isEmpty() ? 0 : v.get(0).size();
    return new AbstractList<T>() {
        public T get(int i) {
            return v.get(i / k).get(i % k);
        }

        public T set(int i, T x) {
            return v.get(i / k).set(i % k, x);
        }

        public int size() {
            return v.size() * k;
        }
    };
}
