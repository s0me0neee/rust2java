// A char as Rust's `escape_debug` writes it; Java may know fewer of the newest characters.
static String esc_char(int c) {
    return switch (c) {
        case 0 -> "\\0";
        case '\t' -> "\\t";
        case '\r' -> "\\r";
        case '\n' -> "\\n";
        case '\\' -> "\\\\";
        case '\'' -> "\\'";
        case '"' -> "\\\"";
        default -> {
            String s = Character.toString(c);
            boolean hidden = (c < ' ' || c > '~') && s.matches("[\\p{C}\\p{Z}\\p{Mn}\\p{Me}]");
            yield hidden ? esc_unicode(c) : s;
        }
    };
}

static String esc_unicode(int c) {
    return "\\u{" + Integer.toHexString(c) + "}";
}
