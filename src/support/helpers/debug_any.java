// `java.util.`: a program may have its own `Map` or `Set`.
static String debug_any(Object o) {
    return switch (o) {
        case null -> "()";
        case String s -> debug_str(s, '"');
        case Character c -> debug_str(c.toString(), '\'');
        case Double d -> debug_float(d);
        case Float f -> debug_float(f);
        case Optional<?> p -> p.map(x -> "Some(" + debug_any(x) + ")").orElse("None");
        case java.util.Map.Entry<?, ?> e ->
                "(" + debug_any(e.getKey()) + ", " + debug_any(e.getValue()) + ")";
        case java.util.Map<?, ?> m ->
                m.entrySet().stream()
                        .map(e -> debug_any(e.getKey()) + ": " + debug_any(e.getValue()))
                        .collect(Collectors.joining(", ", "{", "}"));
        case java.util.Set<?> c ->
                c.stream().map(x -> debug_any(x)).collect(Collectors.joining(", ", "{", "}"));
        case java.util.Collection<?> c ->
                c.stream().map(x -> debug_any(x)).collect(Collectors.joining(", ", "[", "]"));
        default -> debug_own(o);
    };
}

// The `debug()` of a type of the program.
static String debug_own(Object o) {
    try {
        return (String) o.getClass().getMethod("debug").invoke(o);
    } catch (ReflectiveOperationException e) {
        return String.valueOf(o);
    }
}
