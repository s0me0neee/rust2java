static String display_any(Object o) {
    return o instanceof Double || o instanceof Float
            ? display_float((Number) o)
            : String.valueOf(o);
}
