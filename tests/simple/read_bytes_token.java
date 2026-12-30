import java.io.BufferedInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Collectors;
import java.util.stream.Stream;

class Main {
    static final InputStream STDIN = new BufferedInputStream(System.in);

    static String read_token() {
        List<Integer> token =
                Stream.generate(
                                () -> {
                                    try {
                                        return STDIN.read();
                                    } catch (IOException ex) {
                                        throw new UncheckedIOException(ex);
                                    }
                                })
                        .takeWhile(b2 -> b2 != -1)
                        .dropWhile(Character::isWhitespace)
                        .takeWhile(b -> !Character.isWhitespace(b))
                        .collect(Collectors.toCollection(ArrayList::new));
        return token.stream()
                .map(b3 -> String.valueOf((char) (int) b3))
                .collect(Collectors.joining());
    }

    public static void main(String[] args) {
        long n = Long.parseUnsignedLong(read_token());
        long sum = 0L;
        for (int i = 0; i < n; i++) {
            sum += Long.parseLong(read_token());
        }
        System.out.println(sum);
    }
}
