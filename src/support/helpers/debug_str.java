static String debug_str(String s, char q) {
    StringBuilder b = new StringBuilder().append(q);
    s.codePoints().forEach(c -> b.append(switch (c) {
        case '\\' -> "\\\\";
        case '\n' -> "\\n";
        case '\r' -> "\\r";
        case '\t' -> "\\t";
        case 0 -> "\\0";
        default -> c == q ? "\\" + q : Character.isISOControl(c) ? "\\u{" + Integer.toHexString(c) + "}" : Character.toString(c);
    }));
    return b.append(q).toString();
}
