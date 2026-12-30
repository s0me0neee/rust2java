// `{:#?}`: the `{:?}` text with one item per line and trailing commas.
static String debug_pretty(String s) {
    StringBuilder b = new StringBuilder();
    String line = "\n";
    char quote = 0;
    for (int i = 0; i < s.length(); i++) {
        char c = s.charAt(i);
        char next = i + 1 < s.length() ? s.charAt(i + 1) : 0;
        boolean closing = "}])".indexOf(next) >= 0;
        if (quote != 0) {
            b.append(c);
            if (c == '\\') {
                b.append(next);
                i++;
            } else if (c == quote) {
                quote = 0;
            }
        } else if (c == '"' || c == '\'') {
            quote = c;
            b.append(c);
        } else if ("{[(".indexOf(c) >= 0 && closing) {
            b.append(c).append(next);
            i++;
        } else if ("{[(".indexOf(c) >= 0 || c == ',' && !closing) {
            line = c == ',' ? line : line + "    ";
            b.append(c).append(line);
            i += next == ' ' ? 1 : 0;
        } else if ("}])".indexOf(c) >= 0) {
            line = line.substring(0, line.length() - 4);
            b.append(',').append(line).append(c);
        } else if (c != ',' && !(c == ' ' && next == '}')) {
            b.append(c);
        }
    }
    return b.toString();
}
