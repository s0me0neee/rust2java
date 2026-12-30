static String escape_debug(String s) {
    return s.codePoints().mapToObj(c -> esc_char(c)).collect(Collectors.joining());
}

static String escape_default(String s) {
    return s.codePoints()
            .mapToObj(c -> c > 0 && c < 0x7F ? esc_char(c) : esc_unicode(c))
            .collect(Collectors.joining());
}

static String escape_unicode(String s) {
    return s.codePoints().mapToObj(c -> esc_unicode(c)).collect(Collectors.joining());
}
