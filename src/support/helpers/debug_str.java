// `{:?}` of a string or char: only its own quote is escaped.
static String debug_str(String s, char quote) {
    StringBuilder b = new StringBuilder().append(quote);
    s.codePoints()
            .forEach(c -> {
                boolean other = c != quote && (c == '"' || c == '\'');
                b.append(other ? Character.toString(c) : esc_char(c));
            });
    return b.append(quote).toString();
}
