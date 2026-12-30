static char ascii_upper(char c) {
    return c >= 'a' && c <= 'z' ? (char) (c - 32) : c;
}

static char ascii_lower(char c) {
    return c >= 'A' && c <= 'Z' ? (char) (c + 32) : c;
}

static int ascii_upper(int c) {
    return c >= 'a' && c <= 'z' ? c - 32 : c;
}

static int ascii_lower(int c) {
    return c >= 'A' && c <= 'Z' ? c + 32 : c;
}

static int ascii_digit(int c, int radix) {
    return c < 128 ? Character.digit(c, radix) : -1;
}
