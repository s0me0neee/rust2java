static List<Integer> trim_ascii_bytes(List<Integer> b, boolean start, boolean end) {
    String space = " \t\n\f\r";
    int from = 0;
    int to = b.size();
    while (start && from < to && space.indexOf(b.get(from)) >= 0) {
        from++;
    }
    while (end && from < to && space.indexOf(b.get(to - 1)) >= 0) {
        to--;
    }
    return b.subList(from, to);
}

static String esc_ascii(List<Integer> b) {
    StringBuilder s = new StringBuilder();
    for (int c : b) {
        s.append(
                switch (c) {
                    case '\t' -> "\\t";
                    case '\r' -> "\\r";
                    case '\n' -> "\\n";
                    case '\\' -> "\\\\";
                    case '\'' -> "\\'";
                    case '"' -> "\\\"";
                    default ->
                            c >= 0x20 && c < 0x7F
                                    ? Character.toString(c)
                                    : String.format("\\x%02x", c);
                });
    }
    return s.toString();
}

// Each valid stretch of UTF-8 with the broken bytes after it.
static List<Map.Entry<String, List<Integer>>> utf8_chunks(List<Integer> b) {
    List<Map.Entry<String, List<Integer>>> out = new ArrayList<>();
    int start = 0;
    int i = 0;
    while (i < b.size()) {
        int len = utf8_len(b, i);
        if (len < 0) {
            out.add(
                    Map.entry(
                            utf8(b.subList(start, i)), new ArrayList<>(b.subList(i, i - len))));
            start = i - len;
        }
        i += Math.abs(len);
    }
    if (start < i) {
        out.add(Map.entry(utf8(b.subList(start, i)), new ArrayList<>()));
    }
    return out;
}

static String utf8(List<Integer> b) {
    byte[] bytes = new byte[b.size()];
    for (int i = 0; i < bytes.length; i++) {
        bytes[i] = (byte) (int) b.get(i);
    }
    return new String(bytes, StandardCharsets.UTF_8);
}

// The length of the character at `i`; negative for the bytes of a broken one.
static int utf8_len(List<Integer> b, int i) {
    int c = b.get(i);
    int len = c < 0x80 ? 1 : c < 0xC2 ? -1 : c < 0xE0 ? 2 : c < 0xF0 ? 3 : c < 0xF5 ? 4 : -1;
    // The byte after these is limited further: no overlong forms, no surrogates.
    int lo = c == 0xE0 ? 0xA0 : c == 0xF0 ? 0x90 : 0x80;
    int hi = c == 0xED ? 0x9F : c == 0xF4 ? 0x8F : 0xBF;
    for (int j = 1; j < len; j++) {
        int next = i + j < b.size() ? b.get(i + j) : 0;
        if (next < lo || next > hi) {
            return -j;
        }
        lo = 0x80;
        hi = 0xBF;
    }
    return len;
}
