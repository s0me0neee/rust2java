static <T> List<List<T>> slice_split(List<T> v, Predicate<T> p, int n, boolean rev, boolean inclusive) {
List<List<T>> out = new ArrayList<>(); if (n == 0) return out;
if (inclusive) { int start = 0; for (int i = 0; i < v.size(); i++) if (p.test(v.get(i))) { out.add(v.subList(start, i + 1)); start = i + 1; }
if (start < v.size()) out.add(v.subList(start, v.size())); return out; }
if (!rev) { int start = 0; for (int i = 0; i < v.size() && (n < 0 || out.size() < n - 1); i++) if (p.test(v.get(i))) { out.add(v.subList(start, i)); start = i + 1; }
out.add(v.subList(start, v.size())); return out; }
int end = v.size(); for (int i = v.size() - 1; i >= 0 && (n < 0 || out.size() < n - 1); i--) if (p.test(v.get(i))) { out.add(v.subList(i + 1, end)); end = i; }
out.add(v.subList(0, end)); return out; }
static <T> List<List<T>> rchunks(List<T> v, int k, boolean exact) {
List<List<T>> out = new ArrayList<>(); int end = v.size(); for (; end >= k; end -= k) out.add(v.subList(end - k, end));
if (!exact && end > 0) out.add(v.subList(0, end)); return out; }
static <T> List<List<T>> chunks_of(List<T> v, int from, int k) {
List<List<T>> out = new ArrayList<>(); for (int i = from; i + k <= v.size(); i += k) out.add(v.subList(i, i + k)); return out; }
static <T> List<List<T>> chunk_by(List<T> v, BiPredicate<T, T> same) {
List<List<T>> out = new ArrayList<>(); int start = 0;
for (int i = 1; i <= v.size(); i++) if (i == v.size() || !same.test(v.get(i - 1), v.get(i))) { if (i > start) out.add(v.subList(start, i)); start = i; } return out; }
static <T> List<T> flat_view(List<List<T>> v) { int k = v.isEmpty() ? 0 : v.get(0).size(); return new AbstractList<T>() {
public T get(int i) { return v.get(i / k).get(i % k); } public T set(int i, T x) { return v.get(i / k).set(i % k, x); }
public int size() { return v.size() * k; } }; }
