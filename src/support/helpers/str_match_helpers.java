// Start and end of each match, without overlaps.
static List<int[]> str_matches(String s, String p) {
    List<int[]> out = new ArrayList<>();
    int i = 0;
    while (i + p.length() <= s.length()) {
        boolean found = s.startsWith(p, i);
        if (found) {
            out.add(new int[] {i, i + p.length()});
        }
        i += found ? Math.max(1, p.length()) : 1;
    }
    return out;
}

static List<int[]> str_matches(String s, Predicate<Character> p) {
    return IntStream.range(0, s.length())
            .filter(i -> p.test(s.charAt(i)))
            .mapToObj(i -> new int[] {i, i + 1})
            .toList();
}

// From the end: `aaa` has its `aa` at 1.
static List<int[]> str_rmatches(String s, String p) {
    List<int[]> out = new ArrayList<>();
    int i = s.length() - p.length();
    while (i >= 0) {
        boolean found = s.startsWith(p, i);
        if (found) {
            out.add(new int[] {i, i + p.length()});
        }
        i -= found ? Math.max(1, p.length()) : 1;
    }
    return out;
}

static List<int[]> str_rmatches(String s, Predicate<Character> p) {
    return str_matches(s, p).reversed();
}

static List<String> str_split(String s, List<int[]> matches, boolean inclusive) {
    List<String> out = new ArrayList<>();
    int start = 0;
    for (int[] m : matches) {
        out.add(s.substring(start, inclusive ? m[1] : m[0]));
        start = m[1];
    }
    if (!inclusive || start < s.length()) {
        out.add(s.substring(start));
    }
    return out;
}
