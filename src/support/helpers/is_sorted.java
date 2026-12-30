static <T> boolean is_sorted(List<T> v, BiPredicate<T, T> le) {
    for (int i = 1; i < v.size(); i++) {
        if (!le.test(v.get(i - 1), v.get(i))) {
            return false;
        }
    }
    return true;
}
