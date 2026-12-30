// Paths are Strings; these follow `std::path::Path`'s component rules.
static String path_join(String a, String b) {
    if (b.startsWith("/") || a.isEmpty()) {
        return b;
    }
    return a.endsWith("/") ? a + b : a + "/" + b;
}

static String path_trim(String p) {
    int end = p.length();
    while (end > 1 && p.charAt(end - 1) == '/') {
        end--;
    }
    return p.substring(0, end);
}

static Optional<String> path_file_name(String p) {
    String s = path_trim(p);
    String name = s.substring(s.lastIndexOf('/') + 1);
    return name.isEmpty() || name.equals(".") || name.equals("..")
            ? Optional.empty()
            : Optional.of(name);
}

static Optional<String> path_extension(String p) {
    return path_file_name(p)
            .filter(n -> n.lastIndexOf('.') > 0)
            .map(n -> n.substring(n.lastIndexOf('.') + 1));
}

static Optional<String> path_file_stem(String p) {
    return path_file_name(p)
            .map(n -> n.lastIndexOf('.') > 0 ? n.substring(0, n.lastIndexOf('.')) : n);
}

static Optional<String> path_parent(String p) {
    String s = path_trim(p);
    if (s.equals("/") || s.isEmpty()) {
        return Optional.empty();
    }
    int i = s.lastIndexOf('/');
    return Optional.of(i < 0 ? "" : path_trim(s.substring(0, Math.max(i, 1))));
}

static String path_temp_dir() {
    String t = System.getenv("TMPDIR");
    return t == null || t.isEmpty() ? "/tmp" : t;
}

static void fs_remove_all(String p) throws IOException {
    Path dir = Path.of(p);
    if (!Files.exists(dir, LinkOption.NOFOLLOW_LINKS)) {
        throw new NoSuchFileException(p);
    }
    if (!Files.isDirectory(dir, LinkOption.NOFOLLOW_LINKS)) {
        throw new NotDirectoryException(p);
    }
    try (Stream<Path> files = Files.walk(dir)) {
        for (Path file : files.sorted(Comparator.reverseOrder()).toList()) {
            Files.delete(file);
        }
    }
}

static long fs_copy(String from, String to) throws IOException {
    Files.copy(Path.of(from), Path.of(to), StandardCopyOption.REPLACE_EXISTING);
    return Files.size(Path.of(to));
}

static String io_error_kind(Object e) {
    return switch (e) {
        case NoSuchFileException x -> "NotFound";
        case FileNotFoundException x -> "NotFound";
        case FileAlreadyExistsException x -> "AlreadyExists";
        case AccessDeniedException x -> "PermissionDenied";
        case DirectoryNotEmptyException x -> "DirectoryNotEmpty";
        case NotDirectoryException x -> "NotADirectory";
        case EOFException x -> "UnexpectedEof";
        case UncheckedIOException x -> io_error_kind(x.getCause());
        default -> "Other";
    };
}
