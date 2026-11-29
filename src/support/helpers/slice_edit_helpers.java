static <T> void fill_with(List<T> v, Supplier<T> f) { for (int i = 0; i < v.size(); i++) v.set(i, f.get()); }
static <T> void copy_within(List<T> v, int from, int to, int dest) { List<T> part = new ArrayList<>(v.subList(from, to)); for (int k = 0; k < part.size(); k++) v.set(dest + k, part.get(k)); }
static <T> void swap_with_slice(List<T> a, List<T> b) { for (int i = 0; i < a.size(); i++) { T t = a.get(i); a.set(i, b.get(i)); b.set(i, t); } }
@SuppressWarnings("unchecked") static <T> List<T> slice_join(List<List<T>> v, Object sep) {
List<T> out = new ArrayList<>(); for (int i = 0; i < v.size(); i++) {
if (i > 0) { if (sep instanceof List<?> s) out.addAll((List<T>) s); else out.add((T) sep); } out.addAll(v.get(i)); } return out; }
static <T> Optional<List<T>> slice_strip(List<T> v, List<T> pre, List<T> suf) {
int p = pre.size(), s = suf.size();
if (v.size() < p + s || !v.subList(0, p).equals(pre) || !v.subList(v.size() - s, v.size()).equals(suf)) return Optional.empty();
return Optional.of(v.subList(p, v.size() - s)); }
