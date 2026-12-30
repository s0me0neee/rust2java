static String ascii_upper(String s) {
    StringBuilder b = new StringBuilder();
    for (char c : s.toCharArray()) {
        b.append(c >= 'a' && c <= 'z' ? (char) (c - 32) : c);
    }
    return b.toString();
}

static String ascii_lower(String s) {
    StringBuilder b = new StringBuilder();
    for (char c : s.toCharArray()) {
        b.append(c >= 'A' && c <= 'Z' ? (char) (c + 32) : c);
    }
    return b.toString();
}

static String trim_ascii(String s, boolean start, boolean end) {
    String space = " \t\n\f\r";
    int from = 0;
    int to = s.length();
    while (start && from < to && space.indexOf(s.charAt(from)) >= 0) {
        from++;
    }
    while (end && from < to && space.indexOf(s.charAt(to - 1)) >= 0) {
        to--;
    }
    return s.substring(from, to);
}
